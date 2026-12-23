import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { hashFileNormalized, hubSourcePath, toPosixRel } from './lockfile.mjs';

const LEGACY_SCAN_DIRS = [
  '.agents/skills',
  '.agents/hooks',
  '.claude/skills',
  '.cursor/rules',
];

const LEGACY_MEMORY_PATHS = [
  'MEMORY.md',
  'memory-bank',
  '.claude/memory',
  'docs/MEMORY.md',
];

function findLegacyMemoryPaths(projectDir) {
  return LEGACY_MEMORY_PATHS.filter((rel) => fs.existsSync(path.join(projectDir, rel)));
}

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

function walkFiles(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    if (entry.name === '.state' || entry.name === 'node_modules' || entry.name.startsWith('.backup-')) continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkFiles(full, out);
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

function findDifferingLegacyFiles(projectDir, hubDir) {
  const differing = [];
  for (const relDir of LEGACY_SCAN_DIRS) {
    const absDir = path.join(projectDir, relDir);
    if (!fs.existsSync(absDir)) continue;
    const files = walkFiles(absDir);
    for (const absFile of files) {
      const rel = toPosixRel(projectDir, absFile);
      const localHash = hashFileNormalized(absFile);
      const hubCandidate = rel.startsWith('.agents/') ? hubSourcePath(hubDir, rel) : null;
      const hubHash = hubCandidate && fs.existsSync(hubCandidate) ? hashFileNormalized(hubCandidate) : null;
      if (!hubHash || hubHash !== localHash) {
        differing.push({ rel, absFile, reason: hubHash ? 'modified-vs-hub' : 'local-only-or-legacy' });
      }
    }
  }
  return differing;
}

export function runMigrate({ projectDir, hubPath, agents = 'all', packs = 'all', dryRun = false }) {
  const absProject = path.resolve(projectDir);
  if (!fs.existsSync(absProject) || !fs.statSync(absProject).isDirectory()) {
    process.stderr.write(`Error: target project directory does not exist: ${absProject}\n`);
    return { exitCode: 2 };
  }

  const differing = findDifferingLegacyFiles(absProject, hubPath);
  const backupName = `.backup-migrate-${timestampTag()}`;
  const backupRoot = path.join(absProject, '.agents', backupName);

  if (dryRun) {
    process.stdout.write(`[dry-run] Migrate ${absProject} using Hub ${hubPath}\n`);
    process.stdout.write(`[dry-run] Legacy differing files to back up (${differing.length}):\n`);
    for (const item of differing) {
      process.stdout.write(`  - ${item.rel} (${item.reason}) -> .agents/${backupName}/${item.rel}\n`);
    }
    process.stdout.write(`[dry-run] Would run install.mjs (--agents=${agents} --packs=${packs}), generate .agents/skills-lock.json, create .agents/local/candidates/, and register project.\n`);
    return { exitCode: 0, backedUp: differing.map((d) => d.rel), backupDir: null };
  }

  if (differing.length > 0) {
    for (const item of differing) {
      const dest = path.join(backupRoot, item.rel);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      fs.copyFileSync(item.absFile, dest);
    }
    process.stdout.write(`Backed up ${differing.length} differing legacy file(s) to .agents/${backupName}/\n`);
    for (const item of differing) {
      process.stdout.write(`  - ${item.rel} (${item.reason})\n`);
    }
    process.stdout.write('Review backed-up files to decide if any agnostic improvements deserve promotion to the Hub.\n');
  } else {
    process.stdout.write('No differing legacy files found; skipping backup.\n');
  }

  // Invoke Hub's install.mjs to install latest skills, hooks, sync, lockfile, .agents/local/, and registry entry
  const installerPath = path.join(hubPath, '.agents', 'install.mjs');
  execFileSync(
    process.execPath,
    [installerPath, absProject, `--agents=${agents}`, `--packs=${packs}`],
    { stdio: 'inherit', env: process.env },
  );

  const hasExternalLegacy = ['.claude/skills', '.cursor/rules'].filter((d) => fs.existsSync(path.join(absProject, d)));
  if (hasExternalLegacy.length > 0) {
    process.stdout.write(
      `Note: legacy folder(s) preserved untouched for manual review: ${hasExternalLegacy.join(', ')}\n`,
    );
  }

  const legacyMemory = findLegacyMemoryPaths(absProject);
  if (legacyMemory.length > 0) {
    process.stdout.write(
      `Note: legacy memory path(s) preserved untouched: ${legacyMemory.join(', ')}. ` +
        `Consolidate durable entries into .agents/memory/topics/*.md and link them from .agents/memory/MEMORY.md (see .agents/skills/memory-protocol/SKILL.md).\n`,
    );
  }

  return {
    exitCode: 0,
    backedUp: differing.map((d) => d.rel),
    backupDir: differing.length > 0 ? backupRoot : null,
    legacyMemory,
  };
}
