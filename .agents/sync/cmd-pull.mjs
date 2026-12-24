import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { branchExists, createBranch, getHeadCommit, isGitRepo, isWorktreeClean } from './git-ops.mjs';
import { resolveRepoProfile } from '../hooks/lib/detect-profile.mjs';
import {
  buildLockfile,
  computeThreeWayDiff,
  hubSourcePath,
  listManagedFiles,
  readLockfile,
  writeLockfile,
} from './lockfile.mjs';
import { listProjects, registerProject } from './registry.mjs';

function timestampTag(date = new Date()) {
  const pad = (n) => String(n).padStart(2, '0');
  return [
    date.getFullYear(),
    pad(date.getMonth() + 1),
    pad(date.getDate()),
    '-',
    pad(date.getHours()),
    pad(date.getMinutes()),
    pad(date.getSeconds()),
  ].join('');
}

function isProjectOwnedSkill(projectDir, relPath) {
  const m = relPath.match(/^\.agents\/skills\/([^/]+)\//);
  if (!m) return false;
  const skillMd = path.join(projectDir, '.agents', 'skills', m[1], 'SKILL.md');
  if (!fs.existsSync(skillMd)) return false;
  try {
    const head = fs.readFileSync(skillMd, 'utf8').slice(0, 1024);
    return /^\s*kind:\s*project\b/m.test(head);
  } catch {
    return false;
  }
}

function pruneEmptyParents(startDir, stopDir) {
  let cur = path.resolve(startDir);
  const stop = path.resolve(stopDir);
  while (cur !== stop && cur.startsWith(stop)) {
    try {
      if (fs.readdirSync(cur).length === 0) {
        fs.rmdirSync(cur);
        cur = path.dirname(cur);
      } else {
        break;
      }
    } catch {
      break;
    }
  }
}

function pullSingleProject({ projectDir, hubPath, dryRun, branch, force }) {
  const absProject = path.resolve(projectDir);
  const name = path.basename(absProject);
  if (!fs.existsSync(absProject) || !fs.statSync(absProject).isDirectory()) {
    process.stderr.write(`[WARN] Skipping missing project directory: ${absProject}\n`);
    return { name, path: absProject, skipped: true, reason: 'missing', updated: 0, added: 0, deleted: 0, preserved: 0, conflicts: [] };
  }

  const lock = readLockfile(absProject);
  if (!lock) {
    process.stderr.write(`[WARN] ${name}: missing .agents/skills-lock.json. Run "migrate" first.\n`);
    return { name, path: absProject, skipped: true, reason: 'no-lock', updated: 0, added: 0, deleted: 0, preserved: 0, conflicts: [] };
  }

  const packs = lock.packs || 'all';
  const hubFiles = listManagedFiles(hubPath, { packs, packLookupRoot: hubPath });
  const localFiles = listManagedFiles(absProject, { packs, packLookupRoot: hubPath });
  const diff = computeThreeWayDiff({ lockFiles: lock.files || {}, localFiles, hubFiles });

  const toUpdate = diff.filter((d) => d.status === 'upstream-update');
  const toAdd = diff.filter((d) => d.status === 'upstream-added');
  const staleProjectSkills = diff.filter(
    (d) => (d.status === 'upstream-deleted' || (d.status === 'conflict' && !d.hubHash)) && isProjectOwnedSkill(absProject, d.relPath),
  );
  const staleProjectSet = new Set(staleProjectSkills.map((d) => d.relPath));
  const toDelete = diff.filter((d) => d.status === 'upstream-deleted' && !staleProjectSet.has(d.relPath));
  const localDiscoveries = diff.filter((d) => d.status === 'local-discovery');
  const conflicts = diff.filter((d) => d.status === 'conflict' && !staleProjectSet.has(d.relPath));

  const head = getHeadCommit(hubPath);
  const shortSha = head ? head.shortSha : 'uncommi';

  if (dryRun) {
    process.stdout.write(
      `[dry-run] ${name}: +${toAdd.length} added, ~${toUpdate.length} updated, -${toDelete.length} deleted, ${localDiscoveries.length} local preserved, ${conflicts.length} conflict(s)\n`,
    );
    return {
      name,
      path: absProject,
      skipped: false,
      updated: toUpdate.length,
      added: toAdd.length,
      deleted: toDelete.length,
      preserved: localDiscoveries.length,
      conflicts: conflicts.map((c) => c.relPath),
    };
  }

  const hasChanges = toUpdate.length + toAdd.length + toDelete.length + (force ? conflicts.length : 0) > 0;
  if (branch && hasChanges && isGitRepo(absProject)) {
    if (isWorktreeClean(absProject)) {
      const branchName = `chore/sync-agent-skills-${shortSha}`;
      if (!branchExists(absProject, branchName)) {
        createBranch(absProject, branchName);
        process.stdout.write(`${name}: created branch ${branchName}\n`);
      }
    } else {
      process.stderr.write(`[WARN] ${name}: working tree not clean; skipping --branch creation.\n`);
    }
  }

  const nextFiles = { ...(lock.files || {}) };

  for (const item of [...toUpdate, ...toAdd]) {
    const src = hubSourcePath(hubPath, item.relPath);
    const dest = path.join(absProject, item.relPath);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(src, dest);
    nextFiles[item.relPath] = item.hubHash;
  }

  for (const item of staleProjectSkills) {
    delete nextFiles[item.relPath];
  }

  for (const item of toDelete) {
    const dest = path.join(absProject, item.relPath);
    if (fs.existsSync(dest)) {
      fs.unlinkSync(dest);
      pruneEmptyParents(path.dirname(dest), path.join(absProject, '.agents'));
    }
    delete nextFiles[item.relPath];
  }

  // Ensure unchanged files present in Hub are accurately recorded in lockfile
  for (const item of diff) {
    if (item.status === 'unchanged') {
      if (item.hubHash) nextFiles[item.relPath] = item.hubHash;
      else delete nextFiles[item.relPath];
    }
  }

  const unresolvedConflicts = [];
  const forceBackupDir = force && conflicts.length > 0
    ? path.join(absProject, '.agents', `.backup-force-${timestampTag()}`)
    : null;

  for (const item of conflicts) {
    const dest = path.join(absProject, item.relPath);
    const src = hubSourcePath(hubPath, item.relPath);
    if (force) {
      // A forced resolution supersedes the copy a previous pull left for manual merge.
      fs.rmSync(`${dest}.hub-incoming`, { force: true });
      if (fs.existsSync(dest)) {
        const bak = path.join(forceBackupDir, item.relPath);
        fs.mkdirSync(path.dirname(bak), { recursive: true });
        fs.copyFileSync(dest, bak);
      }
      if (item.hubHash && fs.existsSync(src)) {
        fs.mkdirSync(path.dirname(dest), { recursive: true });
        fs.copyFileSync(src, dest);
        nextFiles[item.relPath] = item.hubHash;
      } else {
        if (fs.existsSync(dest)) fs.unlinkSync(dest);
        delete nextFiles[item.relPath];
      }
    } else {
      unresolvedConflicts.push(item.relPath);
      if (item.hubHash && fs.existsSync(src)) {
        const incoming = `${dest}.hub-incoming`;
        fs.mkdirSync(path.dirname(incoming), { recursive: true });
        fs.copyFileSync(src, incoming);
      }
      // Keep old lockHash in nextFiles so conflict remains visible until resolved
      if (item.lockHash) nextFiles[item.relPath] = item.lockHash;
      else delete nextFiles[item.relPath];
    }
  }

  // Refresh agent hook bridges idempotently in case manifest.json added new hooks
  const installerPath = path.join(hubPath, '.agents', 'install.mjs');
  if (fs.existsSync(installerPath)) {
    execFileSync(process.execPath, [installerPath, absProject, '--bridges-only'], {
      stdio: 'pipe',
      env: process.env,
    });
  }

  const detected = resolveRepoProfile(absProject, { writeCache: false });
  const newLock = buildLockfile({ hubDir: hubPath, packs, profile: lock.profile || 'auto', detected, fileHashes: nextFiles });
  writeLockfile(absProject, newLock);
  registerProject({
    hubPath,
    projectPath: absProject,
    name,
    lastSyncedCommit: newLock.syncedCommit,
  });

  process.stdout.write(
    `${name}: synced to ${newLock.syncedShortCommit} (+${toAdd.length} added, ~${toUpdate.length} updated, -${toDelete.length} deleted, ${localDiscoveries.length} local preserved, ${unresolvedConflicts.length} conflict(s))\n`,
  );
  if (unresolvedConflicts.length > 0) {
    process.stderr.write(`[CONFLICT] ${name}: ${unresolvedConflicts.length} file(s) need manual merge (local preserved):\n`);
    for (const rel of unresolvedConflicts) {
      process.stderr.write(`  - ${rel} (Hub version saved as ${rel}.hub-incoming)\n`);
    }
  }

  return {
    name,
    path: absProject,
    skipped: false,
    updated: toUpdate.length,
    added: toAdd.length,
    deleted: toDelete.length,
    preserved: localDiscoveries.length,
    conflicts: unresolvedConflicts,
  };
}

export function runPull({ targetPath = '', all = false, hubPath, dryRun = false, branch = false, force = false }) {
  if (isGitRepo(hubPath) && !isWorktreeClean(hubPath)) {
    process.stderr.write(`[WARN] Hub at ${hubPath} has uncommitted changes. Consider committing before pulling.\n`);
  }

  const targets = all
    ? listProjects().map((p) => p.path)
    : [path.resolve(targetPath || process.cwd())];

  if (all && targets.length === 0) {
    process.stdout.write('No projects registered in ~/.agents-skills-registry.json.\n');
    return { exitCode: 0, results: [] };
  }

  const results = [];
  for (const dir of targets) {
    results.push(pullSingleProject({ projectDir: dir, hubPath, dryRun, branch, force }));
  }

  const totalConflicts = results.reduce((acc, r) => acc + r.conflicts.length, 0);
  if (all) {
    const synced = results.filter((r) => !r.skipped).length;
    const skipped = results.filter((r) => r.skipped).length;
    process.stdout.write(
      `\nPull --all summary: ${synced} project(s) processed, ${skipped} skipped, ${totalConflicts} unresolved conflict(s).\n`,
    );
  }

  return { exitCode: totalConflicts > 0 ? 1 : 0, results };
}
