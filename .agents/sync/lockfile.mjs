import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { getHeadCommit, getRemoteUrl } from './git-ops.mjs';
import { normalizeFsPath } from './registry.mjs';

export const LOCK_SCHEMA_VERSION = 1;
export const LOCK_REL_PATH = '.agents/skills-lock.json';
export const MANAGED_ROOTS = [
  '.agents/skills',
  '.agents/hooks',
  '.agents/sync',
  '.agents/sync.mjs',
];

// Hub folders installed under another path in a project. Lock keys always use the project path.
export const MAPPED_ROOTS = [
  { hub: 'scripts/audit', project: '.agents/audit' },
  { hub: 'prompts/remediation', project: '.agents/remediation' },
];

// Individual runtime scripts copied from Hub `scripts/` into `.agents/scripts/` in target projects.
export const MAPPED_FILES = [
  { hub: 'scripts/pingelo-run.mjs', project: '.agents/scripts/pingelo-run.mjs' },
  { hub: 'scripts/pingelo-exec.mjs', project: '.agents/scripts/pingelo-exec.mjs' },
  { hub: 'scripts/runtime-verify.mjs', project: '.agents/scripts/runtime-verify.mjs' },
  { hub: 'scripts/metrics-summary.mjs', project: '.agents/scripts/metrics-summary.mjs' },
  { hub: 'scripts/lib/exec-trimmer.mjs', project: '.agents/scripts/lib/exec-trimmer.mjs' },
  { hub: 'scripts/lib/metrics.mjs', project: '.agents/scripts/lib/metrics.mjs' },
  { hub: 'scripts/lib/run-adapters.mjs', project: '.agents/scripts/lib/run-adapters.mjs' },
];

// Absolute path in the hub of a managed file named by its project path.
export function hubSourcePath(hubDir, relPosix) {
  for (const f of MAPPED_FILES) {
    if (relPosix === f.project) return path.join(hubDir, f.hub);
  }
  for (const m of MAPPED_ROOTS) {
    if (relPosix === m.project || relPosix.startsWith(`${m.project}/`)) {
      return path.join(hubDir, m.hub, relPosix.slice(m.project.length + 1));
    }
  }
  return path.join(hubDir, relPosix);
}

const EXCLUDED_SEGMENTS = new Set(['.state', 'local', 'memory', '__pycache__', '.git', 'node_modules']);

export function toPosixRel(rootDir, absPath) {
  return path.relative(rootDir, absPath).replace(/\\/g, '/');
}

function isLikelyBinary(buf) {
  const limit = Math.min(buf.length, 8192);
  for (let i = 0; i < limit; i += 1) {
    if (buf[i] === 0) return true;
  }
  return false;
}

export function hashBufferNormalized(buf) {
  if (isLikelyBinary(buf)) {
    return `sha256:${crypto.createHash('sha256').update(buf).digest('hex')}`;
  }
  const lf = buf.toString('utf8').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  return `sha256:${crypto.createHash('sha256').update(lf, 'utf8').digest('hex')}`;
}

export function hashFileNormalized(absPath) {
  if (!fs.existsSync(absPath)) return null;
  const stat = fs.statSync(absPath);
  if (!stat.isFile()) return null;
  return hashBufferNormalized(fs.readFileSync(absPath));
}

function getSkillPack(hubRoot, skillName, thirdPartyLock) {
  if (thirdPartyLock[skillName]?.pack) return thirdPartyLock[skillName].pack;
  const skillFile = path.join(hubRoot, '.agents', 'skills', skillName, 'SKILL.md');
  if (!fs.existsSync(skillFile)) return 'core';
  const m = fs.readFileSync(skillFile, 'utf8').match(/^  pack:\s*(.+)$/m);
  return m ? m[1].trim() : 'core';
}

function loadThirdPartyLock(rootDir) {
  const file = path.join(rootDir, 'skills-lock.json');
  if (!fs.existsSync(file)) return {};
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8')).skills || {};
  } catch {
    return {};
  }
}

export function isExcludedManagedPath(relPosix) {
  if (
    relPosix === LOCK_REL_PATH ||
    relPosix === '.agents/pingelo.lock' ||
    relPosix === '.agents/memory' ||
    relPosix.startsWith('.agents/memory/') ||
    relPosix === '.agents/local' ||
    relPosix.startsWith('.agents/local/') ||
    relPosix.endsWith('.hub-incoming') ||
    relPosix.startsWith('.agents/.backup-migrate-') ||
    relPosix.startsWith('.agents/.backup-force-') ||
    /^\.agents\/hooks\/lib\/test-fixtures-[^/]+\.mjs$/.test(relPosix)
  ) {
    return true;
  }
  const parts = relPosix.split('/');
  return parts.some((seg) => EXCLUDED_SEGMENTS.has(seg));
}

export function listManagedFiles(rootDir, opts = {}) {
  const packsOpt = opts.packs || 'all';
  const selectedPacks =
    packsOpt === 'all'
      ? null
      : new Set(String(packsOpt).split(',').map((p) => p.trim()).filter(Boolean));
  const packLookupRoot = opts.packLookupRoot || rootDir;
  const thirdPartyLock = selectedPacks ? loadThirdPartyLock(packLookupRoot) : {};
  const map = {};

  function walk(absDir) {
    for (const entry of fs.readdirSync(absDir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      if (EXCLUDED_SEGMENTS.has(entry.name) || entry.name.startsWith('.backup-')) continue;
      const full = path.join(absDir, entry.name);
      const rel = toPosixRel(rootDir, full);
      if (isExcludedManagedPath(rel)) continue;
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.isFile()) {
        map[rel] = hashFileNormalized(full);
      }
    }
  }

  for (const managed of MANAGED_ROOTS) {
    const abs = path.join(rootDir, managed);
    if (!fs.existsSync(abs)) continue;
    const stat = fs.statSync(abs);
    if (stat.isFile()) {
      const rel = toPosixRel(rootDir, abs);
      if (!isExcludedManagedPath(rel)) map[rel] = hashFileNormalized(abs);
      continue;
    }
    if (managed === '.agents/skills' && selectedPacks) {
      for (const entry of fs.readdirSync(abs, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
        if (!entry.isDirectory()) continue;
        const pack = getSkillPack(packLookupRoot, entry.name, thirdPartyLock);
        if (!selectedPacks.has(pack)) continue;
        walk(path.join(abs, entry.name));
      }
    } else {
      walk(abs);
    }
  }
  const isHub = opts.isHub ?? isHubDirectory(rootDir);
  for (const m of MAPPED_ROOTS) {
    const abs = path.join(rootDir, isHub ? m.hub : m.project);
    if (!fs.existsSync(abs) || !fs.statSync(abs).isDirectory()) continue;
    const before = new Set(Object.keys(map));
    walk(abs);
    if (!isHub) continue;
    // Re-key hub paths (scripts/audit/x) to their project paths (.agents/audit/x).
    for (const rel of Object.keys(map)) {
      if (before.has(rel) || !rel.startsWith(`${m.hub}/`)) continue;
      map[`${m.project}/${rel.slice(m.hub.length + 1)}`] = map[rel];
      delete map[rel];
    }
  }
  for (const f of MAPPED_FILES) {
    const abs = path.join(rootDir, isHub ? f.hub : f.project);
    if (!fs.existsSync(abs) || !fs.statSync(abs).isFile()) continue;
    map[f.project] = hashFileNormalized(abs);
  }
  return map;
}

export function readLockfile(projectDir) {
  const file = path.join(projectDir, LOCK_REL_PATH);
  if (!fs.existsSync(file)) return null;
  const parsed = JSON.parse(fs.readFileSync(file, 'utf8'));
  if (parsed?.schemaVersion !== LOCK_SCHEMA_VERSION || !parsed.files || typeof parsed.files !== 'object') {
    return null;
  }
  return parsed;
}

export function writeLockfile(projectDir, lockObj) {
  const file = path.join(projectDir, LOCK_REL_PATH);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const sortedFiles = {};
  for (const key of Object.keys(lockObj.files || {}).sort()) {
    sortedFiles[key] = lockObj.files[key];
  }
  const normalized = { ...lockObj, files: sortedFiles };
  const tmp = `${file}.${process.pid}.${Date.now()}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(normalized, null, 2) + '\n', 'utf8');
  fs.renameSync(tmp, file);
  writeStatCache(projectDir, sortedFiles);
  return file;
}

export function writeStatCache(projectDir, fileHashes) {
  try {
    const cacheDir = path.join(projectDir, '.agents', '.state');
    fs.mkdirSync(cacheDir, { recursive: true });
    const entries = {};
    for (const [rel, hash] of Object.entries(fileHashes || {})) {
      if (!rel.startsWith('.agents/skills/') && !rel.startsWith('.agents/hooks/')) continue;
      try {
        const st = fs.statSync(path.join(projectDir, rel));
        if (st.isFile()) entries[rel] = { mtimeMs: st.mtimeMs, size: st.size, hash };
      } catch {
        // Ignore missing files
      }
    }
    const cachePath = path.join(cacheDir, 'sync-stat-cache.json');
    fs.writeFileSync(cachePath, JSON.stringify(entries), 'utf8');
  } catch {
    // Non-fatal performance cache
  }
}

export function buildLockfile({ hubDir, packs = 'all', profile = 'auto', detected = null, fileHashes }) {
  const normHub = normalizeFsPath(hubDir);
  const head = getHeadCommit(hubDir);
  const remoteUrl = getRemoteUrl(hubDir);
  return {
    schemaVersion: LOCK_SCHEMA_VERSION,
    profile: ['auto', 'lite', 'standard', 'factory'].includes(profile) ? profile : 'auto',
    ...(detected ? { detected: { structuralProfile: detected.structuralProfile, domains: detected.domains } } : {}),
    hub: {
      name: path.basename(normHub),
      remoteUrl: remoteUrl || '',
      localPath: normHub,
    },
    syncedCommit: head ? head.sha : 'UNCOMMITTED',
    syncedShortCommit: head ? head.shortSha : 'uncommi',
    syncedAt: new Date().toISOString(),
    packs: packs || 'all',
    managedRoots: [...MANAGED_ROOTS, ...MAPPED_ROOTS.map((m) => m.project), '.agents/scripts'],
    files: fileHashes,
  };
}

export function isHubDirectory(dir) {
  if (!dir || !fs.existsSync(dir)) return false;
  return (
    fs.existsSync(path.join(dir, '.agents', 'install.mjs')) &&
    fs.existsSync(path.join(dir, '.agents', 'hooks', 'manifest.json')) &&
    fs.existsSync(path.join(dir, '.agents', 'skills'))
  );
}

export function resolveHubPath({ lock = null, cliHubPath = '', scriptHubCandidate = '' } = {}) {
  const candidates = [];
  if (process.env.AGENTS_HUB_PATH && process.env.AGENTS_HUB_PATH.trim()) {
    candidates.push(path.resolve(process.env.AGENTS_HUB_PATH.trim()));
  }
  if (cliHubPath) candidates.push(path.resolve(cliHubPath));
  if (lock?.hub?.localPath) candidates.push(path.resolve(lock.hub.localPath));
  if (scriptHubCandidate) candidates.push(path.resolve(scriptHubCandidate));

  for (const c of candidates) {
    if (isHubDirectory(c)) {
      return { ok: true, hubPath: normalizeFsPath(c), remoteUrl: lock?.hub?.remoteUrl || getRemoteUrl(c) };
    }
  }
  return {
    ok: false,
    hubPath: lock?.hub?.localPath || '',
    remoteUrl: lock?.hub?.remoteUrl || '',
  };
}

/**
 * 3-Way Diff Engine comparing lock (last sync), local (project disk), and hub (current Hub).
 */
export function computeThreeWayDiff({ lockFiles = {}, localFiles = {}, hubFiles = {} }) {
  const allPaths = new Set([...Object.keys(lockFiles), ...Object.keys(localFiles), ...Object.keys(hubFiles)]);
  const entries = [];

  for (const relPath of [...allPaths].sort()) {
    const lockH = lockFiles[relPath] || null;
    const localH = localFiles[relPath] || null;
    const hubH = hubFiles[relPath] || null;

    let status = 'unchanged';
    if (lockH && localH && hubH) {
      if (localH === lockH && hubH === lockH) status = 'unchanged';
      else if (localH === lockH && hubH !== lockH) status = 'upstream-update';
      else if (localH !== lockH && hubH === lockH) status = 'local-discovery';
      else if (localH === hubH) status = 'unchanged';
      else status = 'conflict';
    } else if (!lockH && !localH && hubH) {
      status = 'upstream-added';
    } else if (lockH && localH && !hubH) {
      status = localH === lockH ? 'upstream-deleted' : 'conflict';
    } else if (!lockH && localH && !hubH) {
      status = 'local-discovery';
    } else if (!lockH && localH && hubH) {
      status = localH === hubH ? 'unchanged' : 'conflict';
    } else if (lockH && !localH && hubH) {
      status = hubH === lockH ? 'local-discovery' : 'conflict';
    } else if (lockH && !localH && !hubH) {
      status = 'unchanged';
    }

    entries.push({ relPath, status, lockHash: lockH, localHash: localH, hubHash: hubH });
  }

  return entries;
}
