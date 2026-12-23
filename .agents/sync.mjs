#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runMigrate } from './sync/cmd-migrate.mjs';
import { runPromote } from './sync/cmd-promote.mjs';
import { runPull } from './sync/cmd-pull.mjs';
import { getHeadCommit } from './sync/git-ops.mjs';
import {
  computeThreeWayDiff,
  isHubDirectory,
  listManagedFiles,
  readLockfile,
  resolveHubPath,
} from './sync/lockfile.mjs';
import {
  listProjects,
  pruneRegistry,
  registerProject,
  unregisterProject,
} from './sync/registry.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SCRIPT_REPO_ROOT = path.resolve(HERE, '..');

function parseCliArgs(argv) {
  const [cmd = 'help', ...rest] = argv;
  const positional = [];
  const flags = {};
  for (const arg of rest) {
    if (arg.startsWith('--')) {
      const eq = arg.indexOf('=');
      if (eq >= 0) flags[arg.slice(2, eq)] = arg.slice(eq + 1);
      else flags[arg.slice(2)] = true;
    } else {
      positional.push(arg);
    }
  }
  return { cmd, positional, flags };
}

function printHelp() {
  process.stdout.write(
    `Usage: node .agents/sync.mjs <command> [target] [options]\n\n` +
      `Commands:\n` +
      `  status [path | --all]           Show sync state, pending updates, and local discoveries\n` +
      `  migrate <path> [--agents=...]   Migrate a legacy project without skills-lock.json\n` +
      `                 [--packs=all] [--dry-run]\n` +
      `  pull [path | --all] [--dry-run] Apply 3-way updates from Hub without losing local changes\n` +
      `       [--branch] [--force]\n` +
      `  promote [path] [--files=a,b]    Promote agnostic local discoveries to a clean Hub branch\n` +
      `          [--include-local] [--branch=name] [--message="..."]\n` +
      `          [--push] [--pr] [--dry-run] [--allow-leaks]\n` +
      `  register <path>                 Add a project to ~/.agents-skills-registry.json\n` +
      `  unregister <path>               Remove a project from ~/.agents-skills-registry.json\n` +
      `  prune                           Remove missing directories from ~/.agents-skills-registry.json\n`,
  );
}

function requireHub(lock, cliHubPath) {
  const resolved = resolveHubPath({
    lock,
    cliHubPath,
    scriptHubCandidate: isHubDirectory(SCRIPT_REPO_ROOT) ? SCRIPT_REPO_ROOT : '',
  });
  if (resolved.ok) return resolved.hubPath;
  process.stderr.write(`Error: Hub repository not found locally (expected: ${resolved.hubPath || 'unset'}).\n`);
  if (resolved.remoteUrl) {
    process.stderr.write(
      `Configure AGENTS_HUB_PATH=/path/to/hub or clone the Hub first:\n` +
        `  git clone ${resolved.remoteUrl} /path/to/hub\n`,
    );
  } else {
    process.stderr.write('Set AGENTS_HUB_PATH=/path/to/pingelo-skills and retry.\n');
  }
  return null;
}

function evaluateProjectStatus(projectDir, hubPath, hubHeadShort) {
  const abs = path.resolve(projectDir);
  const name = path.basename(abs);
  if (!fs.existsSync(abs) || !fs.statSync(abs).isDirectory()) {
    return { name, synced: '-', hub: hubHeadShort, state: 'MISSING', updates: 0, local: 0, conflicts: 0 };
  }
  const lock = readLockfile(abs);
  if (!lock) {
    return { name, synced: '-', hub: hubHeadShort, state: 'LEGACY-NO-LOCK', updates: 0, local: 0, conflicts: 0 };
  }
  const packs = lock.packs || 'all';
  const hubFiles = listManagedFiles(hubPath, { packs, packLookupRoot: hubPath });
  const localFiles = listManagedFiles(abs, { packs, packLookupRoot: hubPath });
  const diff = computeThreeWayDiff({ lockFiles: lock.files || {}, localFiles, hubFiles });

  const updates = diff.filter((d) =>
    d.status === 'upstream-update' || d.status === 'upstream-added' || d.status === 'upstream-deleted',
  ).length;
  const local = diff.filter((d) => d.status === 'local-discovery').length;
  const conflicts = diff.filter((d) => d.status === 'conflict').length;
  const commitBehind = Boolean(hubHeadShort !== 'uncommi' && lock.syncedShortCommit !== hubHeadShort);

  let state = 'UP-TO-DATE';
  if (conflicts > 0) state = 'CONFLICTS';
  else if (updates > 0 || commitBehind) state = 'BEHIND';
  else if (local > 0) state = 'LOCAL-CHANGES';

  return {
    name,
    synced: lock.syncedShortCommit || '-',
    hub: hubHeadShort,
    state,
    updates,
    local,
    conflicts,
  };
}

function formatTable(rows) {
  const headers = ['PROJECT', 'SYNCED', 'HUB', 'STATE', 'UPDATES', 'LOCAL', 'CONFLICTS'];
  const matrix = [
    headers,
    ...rows.map((r) => [r.name, r.synced, r.hub, r.state, String(r.updates), String(r.local), String(r.conflicts)]),
  ];
  const widths = headers.map((_, col) => Math.max(...matrix.map((row) => row[col].length)));
  const fmt = (row) => row.map((cell, i) => cell.padEnd(widths[i])).join('  ');
  return [fmt(matrix[0]), widths.map((w) => '-'.repeat(w)).join('  '), ...matrix.slice(1).map(fmt)].join('\n') + '\n';
}

export function runSyncCli(argv = process.argv.slice(2)) {
  const { cmd, positional, flags } = parseCliArgs(argv);
  if (cmd === 'help' || cmd === '--help' || cmd === '-h') {
    printHelp();
    return 0;
  }

  if (cmd === 'register') {
    const target = positional[0] || process.cwd();
    const abs = path.resolve(target);
    if (!fs.existsSync(abs) || !fs.statSync(abs).isDirectory()) {
      process.stderr.write(`Error: directory does not exist: ${abs}\n`);
      return 2;
    }
    const lock = readLockfile(abs);
    const hubPath = lock?.hub?.localPath || (isHubDirectory(SCRIPT_REPO_ROOT) ? SCRIPT_REPO_ROOT : '');
    registerProject({ hubPath, projectPath: abs, lastSyncedCommit: lock?.syncedCommit || '' });
    process.stdout.write(`Registered ${path.basename(abs)} (${abs})\n`);
    return 0;
  }

  if (cmd === 'unregister') {
    const target = positional[0] || process.cwd();
    const { removed } = unregisterProject(target);
    process.stdout.write(removed > 0 ? `Unregistered ${path.resolve(target)}\n` : `Project not found in registry.\n`);
    return 0;
  }

  if (cmd === 'prune') {
    const { removed } = pruneRegistry();
    process.stdout.write(`Pruned ${removed.length} missing project(s) from registry.\n`);
    return 0;
  }

  if (cmd === 'status') {
    const all = Boolean(flags.all);
    const targets = all ? listProjects().map((p) => p.path) : [path.resolve(positional[0] || process.cwd())];
    if (all && targets.length === 0) {
      process.stdout.write('No projects registered in ~/.agents-skills-registry.json.\n');
      return 0;
    }
    const firstLock = targets.map((t) => (fs.existsSync(t) ? readLockfile(t) : null)).find(Boolean) || null;
    const hubPath = requireHub(firstLock, flags.hub || '');
    if (!hubPath) return 1;
    const head = getHeadCommit(hubPath);
    const hubShort = head ? head.shortSha : 'uncommi';
    const rows = targets.map((t) => evaluateProjectStatus(t, hubPath, hubShort));
    process.stdout.write(formatTable(rows));
    return 0;
  }

  if (cmd === 'migrate') {
    const target = positional[0];
    if (!target) {
      process.stderr.write('Usage: node .agents/sync.mjs migrate <project-path> [--agents=all] [--packs=all] [--dry-run]\n');
      return 2;
    }
    const hubPath = requireHub(null, flags.hub || '');
    if (!hubPath) return 1;
    const res = runMigrate({
      projectDir: target,
      hubPath,
      agents: typeof flags.agents === 'string' ? flags.agents : 'all',
      packs: typeof flags.packs === 'string' ? flags.packs : 'all',
      dryRun: Boolean(flags['dry-run']),
    });
    return res.exitCode;
  }

  if (cmd === 'pull') {
    const all = Boolean(flags.all);
    const target = positional[0] || process.cwd();
    const lock = !all && fs.existsSync(target) ? readLockfile(path.resolve(target)) : null;
    const hubPath = requireHub(lock, flags.hub || '');
    if (!hubPath) return 1;
    const res = runPull({
      targetPath: target,
      all,
      hubPath,
      dryRun: Boolean(flags['dry-run']),
      branch: Boolean(flags.branch),
      force: Boolean(flags.force),
    });
    return res.exitCode;
  }

  if (cmd === 'promote') {
    const target = positional[0] || process.cwd();
    const lock = fs.existsSync(target) ? readLockfile(path.resolve(target)) : null;
    const hubPath = requireHub(lock, flags.hub || '');
    if (!hubPath) return 1;
    const filesFilter = typeof flags.files === 'string'
      ? flags.files.split(',').map((s) => s.trim()).filter(Boolean)
      : [];
    const res = runPromote({
      projectDir: target,
      hubPath,
      filesFilter,
      includeLocal: Boolean(flags['include-local']),
      branchName: typeof flags.branch === 'string' ? flags.branch : '',
      message: typeof flags.message === 'string' ? flags.message : '',
      push: Boolean(flags.push),
      pr: Boolean(flags.pr),
      dryRun: Boolean(flags['dry-run']),
      allowLeaks: Boolean(flags['allow-leaks']),
    });
    return res.exitCode;
  }

  process.stderr.write(`Unknown command: ${cmd}\n`);
  printHelp();
  return 2;
}

if (process.argv[1]?.endsWith('sync.mjs')) {
  process.exit(runSyncCli());
}
