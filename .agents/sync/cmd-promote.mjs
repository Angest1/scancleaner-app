import fs from 'node:fs';
import path from 'node:path';
import {
  branchExists,
  createBranch,
  createPullRequest,
  getCurrentBranch,
  isGitRepo,
  isWorktreeClean,
  pushBranch,
  stageAndCommit,
} from './git-ops.mjs';
import { scanCandidatesForLeaks } from './leak-guard.mjs';
import { computeThreeWayDiff, listManagedFiles, readLockfile, toPosixRel } from './lockfile.mjs';

function formatBranchStamp(date = new Date()) {
  const pad = (n) => String(n).padStart(2, '0');
  return `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}-${pad(date.getHours())}${pad(date.getMinutes())}`;
}

function sanitizeBranchSegment(name) {
  return String(name || 'project')
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 40) || 'project';
}

function collectLocalCandidates(projectDir) {
  const candidatesDir = path.join(projectDir, '.agents', 'local', 'candidates');
  const results = [];
  const invalid = [];
  if (!fs.existsSync(candidatesDir)) return { results, invalid };

  function walk(dir) {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.isFile()) {
        const sub = toPosixRel(candidatesDir, full);
        if (sub.startsWith('skills/') || sub.startsWith('hooks/')) {
          results.push({
            srcAbs: full,
            displayPath: `.agents/local/candidates/${sub}`,
            targetRel: `.agents/${sub}`,
          });
        } else {
          invalid.push(`.agents/local/candidates/${sub}`);
        }
      }
    }
  }
  walk(candidatesDir);
  return { results, invalid };
}

export function runPromote({
  projectDir,
  hubPath,
  filesFilter = [],
  includeLocal = false,
  branchName = '',
  message = '',
  push = false,
  pr = false,
  dryRun = false,
  allowLeaks = false,
}) {
  const absProject = path.resolve(projectDir);
  const projectName = path.basename(absProject);
  const lock = readLockfile(absProject);
  if (!lock) {
    process.stderr.write(`Error: ${absProject} has no .agents/skills-lock.json. Run "migrate" first.\n`);
    return { exitCode: 1 };
  }

  const packs = lock.packs || 'all';
  const hubFiles = listManagedFiles(hubPath, { packs, packLookupRoot: hubPath });
  const localFiles = listManagedFiles(absProject, { packs, packLookupRoot: hubPath });
  const diff = computeThreeWayDiff({ lockFiles: lock.files || {}, localFiles, hubFiles });

  let candidates = diff
    .filter((d) => d.status === 'local-discovery' && d.localHash)
    .map((d) => ({
      srcAbs: path.join(absProject, d.relPath),
      displayPath: d.relPath,
      targetRel: d.relPath,
    }));

  if (includeLocal) {
    const localRes = collectLocalCandidates(absProject);
    if (localRes.invalid.length > 0) {
      process.stderr.write(
        'Error: files in .agents/local/candidates/ must live under skills/ or hooks/ (e.g. .agents/local/candidates/skills/<name>/SKILL.md):\n',
      );
      for (const p of localRes.invalid) process.stderr.write(`  - ${p}\n`);
      return { exitCode: 1 };
    }
    candidates = [...candidates, ...localRes.results];
  }

  if (filesFilter.length > 0) {
    const normFilters = filesFilter.map((f) => f.replace(/\\/g, '/').replace(/^\.\//, ''));
    candidates = candidates.filter((c) =>
      normFilters.some((f) => c.targetRel === f || c.displayPath === f || c.targetRel.endsWith(`/${f}`)),
    );
  }

  if (candidates.length === 0) {
    process.stdout.write(`No local discoveries ready to promote from ${projectName}.\n`);
    return { exitCode: 0, promoted: [] };
  }

  // Anti-leak scan
  const leakFindings = scanCandidatesForLeaks(absProject, candidates);
  if (leakFindings.length > 0) {
    process.stderr.write(`[LEAK-GUARD] Detected ${leakFindings.length} potential project-specific leak(s):\n`);
    for (const f of leakFindings) {
      process.stderr.write(`  - ${f.file}:${f.line} — ${f.reason} (${f.snippet})\n`);
    }
    if (!allowLeaks) {
      process.stderr.write('Promote aborted. Remove project-specific references or re-run with --allow-leaks.\n');
      return { exitCode: 1, leaks: leakFindings };
    }
    process.stderr.write('[WARN] Proceeding despite leak findings because --allow-leaks was passed.\n');
  }

  // Verify Hub Git state
  if (!isGitRepo(hubPath)) {
    process.stderr.write(`Error: Hub at ${hubPath} is not a Git repository.\n`);
    return { exitCode: 1 };
  }
  if (!isWorktreeClean(hubPath)) {
    process.stderr.write(
      `Error: Hub working tree at ${hubPath} is not clean. Commit or stash changes in the Hub before promoting.\n`,
    );
    return { exitCode: 1 };
  }

  const targetBranch =
    branchName || `feat/promote-${sanitizeBranchSegment(projectName)}-${formatBranchStamp()}`;

  if (dryRun) {
    process.stdout.write(`[dry-run] Would create branch ${targetBranch} in Hub (${hubPath}) with ${candidates.length} file(s):\n`);
    for (const c of candidates) {
      process.stdout.write(`  - ${c.displayPath} -> ${c.targetRel}\n`);
    }
    return { exitCode: 0, branch: targetBranch, promoted: candidates.map((c) => c.targetRel) };
  }

  if (branchExists(hubPath, targetBranch)) {
    process.stderr.write(`Error: branch "${targetBranch}" already exists in Hub. Pass --branch=<unique-name>.\n`);
    return { exitCode: 1 };
  }

  const prevBranch = getCurrentBranch(hubPath);
  createBranch(hubPath, targetBranch);

  const promotedRelPaths = [];
  for (const c of candidates) {
    const dest = path.join(hubPath, c.targetRel);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(c.srcAbs, dest);
    promotedRelPaths.push(c.targetRel);
  }

  // Validate manifest.json if touched
  if (promotedRelPaths.includes('.agents/hooks/manifest.json')) {
    try {
      JSON.parse(fs.readFileSync(path.join(hubPath, '.agents/hooks/manifest.json'), 'utf8'));
    } catch (err) {
      process.stderr.write(`Error: promoted manifest.json is invalid JSON: ${err.message}\n`);
      return { exitCode: 1 };
    }
  }

  const commitTitle =
    message || `feat(skills): promote ${promotedRelPaths.length} improvement(s) from ${projectName}`;
  const commitBody = `${commitTitle}\n\nPromoted from: ${projectName}\nFiles:\n${promotedRelPaths.map((p) => `- ${p}`).join('\n')}`;
  const commit = stageAndCommit(hubPath, promotedRelPaths, commitBody);

  process.stdout.write(
    `Promoted ${promotedRelPaths.length} file(s) to Hub branch ${targetBranch} (commit ${commit?.shortSha || 'unknown'}).\n`,
  );

  if (push || pr) {
    try {
      pushBranch(hubPath, targetBranch);
      process.stdout.write(`Pushed branch ${targetBranch} to origin.\n`);
    } catch (err) {
      process.stderr.write(`[WARN] Push failed: ${err.message}\n`);
    }
  }

  if (pr) {
    const prRes = createPullRequest(hubPath, commitTitle, commitBody);
    if (prRes.ok) process.stdout.write(`Pull request created: ${prRes.url}\n`);
    else process.stderr.write(`[WARN] ${prRes.error}\n`);
  }

  const hubSyncScript = path.join(hubPath, '.agents', 'sync.mjs').replace(/\\/g, '/');
  process.stdout.write(
    `\nNext steps:\n` +
      `  1. Review & merge branch "${targetBranch}" into "${prevBranch || 'main'}" in the Hub (${hubPath}).\n` +
      `  2. Propagate to all registered projects:\n` +
      `     node "${hubSyncScript}" pull --all\n`,
  );

  return { exitCode: 0, branch: targetBranch, commit, promoted: promotedRelPaths };
}
