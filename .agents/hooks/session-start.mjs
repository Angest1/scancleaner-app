#!/usr/bin/env node
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { emitContext, loadManifest, parseHookEvent } from './lib/harness.mjs';
import { t } from './lib/lang.mjs';

function readGitHeadFast(repoDir) {
  try {
    const dotGit = path.join(repoDir, '.git');
    if (!fs.existsSync(dotGit)) return null;
    let gitDir = dotGit;
    if (fs.statSync(dotGit).isFile()) {
      const m = fs.readFileSync(dotGit, 'utf8').trim().match(/^gitdir:\s*(.+)$/i);
      if (!m) return null;
      gitDir = path.resolve(repoDir, m[1].trim());
    }
    const headRaw = fs.readFileSync(path.join(gitDir, 'HEAD'), 'utf8').trim();
    if (/^[0-9a-f]{40}$/i.test(headRaw)) return headRaw;
    const refMatch = headRaw.match(/^ref:\s*(.+)$/);
    if (!refMatch) return null;
    const refName = refMatch[1].trim();
    const looseRef = path.join(gitDir, ...refName.split('/'));
    if (fs.existsSync(looseRef)) {
      const sha = fs.readFileSync(looseRef, 'utf8').trim();
      if (/^[0-9a-f]{40}$/i.test(sha)) return sha;
    }
    const packedFile = path.join(gitDir, 'packed-refs');
    if (fs.existsSync(packedFile)) {
      for (const line of fs.readFileSync(packedFile, 'utf8').split(/\r?\n/)) {
        if (!line || line.startsWith('#') || line.startsWith('^')) continue;
        const [sha, ref] = line.trim().split(/\s+/);
        if (ref === refName && /^[0-9a-f]{40}$/i.test(sha)) return sha;
      }
    }
    return null;
  } catch {
    return null;
  }
}

function hashBufferFast(buf) {
  const limit = Math.min(buf.length, 8192);
  for (let i = 0; i < limit; i += 1) {
    if (buf[i] === 0) return `sha256:${crypto.createHash('sha256').update(buf).digest('hex')}`;
  }
  const lf = buf.toString('utf8').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  return `sha256:${crypto.createHash('sha256').update(lf, 'utf8').digest('hex')}`;
}

function loadStatCache(projectRoot) {
  try {
    return JSON.parse(fs.readFileSync(path.join(projectRoot, '.agents', '.state', 'sync-stat-cache.json'), 'utf8')) || {};
  } catch {
    return {};
  }
}

function saveStatCache(projectRoot, cache) {
  try {
    const stateDir = path.join(projectRoot, '.agents', '.state');
    fs.mkdirSync(stateDir, { recursive: true });
    fs.writeFileSync(path.join(stateDir, 'sync-stat-cache.json'), JSON.stringify(cache), 'utf8');
  } catch {
    // Non-fatal: cache is an optimization only
  }
}

function checkHubSpokeSyncFast(projectRoot, lock) {
  const notices = [];
  const hubPath = (process.env.AGENTS_HUB_PATH || '').trim() || lock?.hub?.localPath || '';
  if (hubPath) {
    const hubHead = readGitHeadFast(hubPath);
    if (hubHead && lock.syncedCommit && lock.syncedCommit !== 'UNCOMMITTED' && hubHead !== lock.syncedCommit) {
      const shortLock = lock.syncedShortCommit || lock.syncedCommit.slice(0, 7);
      const shortHub = hubHead.slice(0, 7);
      notices.push(
        t(`[skills-sync] Skills out of date (project: ${shortLock} vs hub: ${shortHub}). Run: node .agents/sync.mjs pull`, `[skills-sync] Skills desactualizadas (proyecto: ${shortLock} vs hub: ${shortHub}). Ejecuta: node .agents/sync.mjs pull`),
      );
    }
  }

  const cache = loadStatCache(projectRoot);
  let cacheDirty = false;
  const rootPrefix = projectRoot.endsWith(path.sep) ? projectRoot : projectRoot + path.sep;
  let localMods = 0;
  for (const [rel, expectedHash] of Object.entries(lock.files || {})) {
    if (!rel.startsWith('.agents/skills/') && !rel.startsWith('.agents/hooks/')) continue;
    const abs = rootPrefix + rel;
    const st = fs.statSync(abs, { throwIfNoEntry: false });
    if (!st) {
      localMods += 1;
      continue;
    }
    const cached = cache[rel];
    if (cached && cached.mtimeMs === st.mtimeMs && cached.size === st.size) {
      if (cached.hash !== expectedHash) localMods += 1;
      continue;
    }
    try {
      const actualHash = hashBufferFast(fs.readFileSync(abs));
      cache[rel] = { mtimeMs: st.mtimeMs, size: st.size, hash: actualHash };
      cacheDirty = true;
      if (actualHash !== expectedHash) localMods += 1;
    } catch {
      localMods += 1;
    }
  }
  if (cacheDirty) saveStatCache(projectRoot, cache);
  if (localMods > 0) {
    notices.push(
      t(`[skills-sync] ${localMods} local improvements not promoted to the Hub. When they are agnostic, run: node .agents/sync.mjs promote`, `[skills-sync] Detectadas ${localMods} mejoras locales sin promover al Hub. Cuando sean agnósticas, ejecuta: node .agents/sync.mjs promote`),
    );
  }
  return notices;
}

function checkLockPassive(projectRoot) {
  const notes = [];
  const syncNotices = [];

  const pingeloLock = path.join(projectRoot, '.agents', 'pingelo.lock');
  if (fs.existsSync(pingeloLock)) {
    try {
      const txt = fs.readFileSync(pingeloLock, 'utf8');
      const vMatch = txt.match(/^version=(.+)$/m);
      const pMatch = txt.match(/^packs=(.+)$/m);
      notes.push(`pingelo.lock: v${vMatch ? vMatch[1].trim() : 'unknown'} (packs: ${pMatch ? pMatch[1].trim() : 'all'})`);
    } catch {
      notes.push('pingelo.lock: unreadable');
    }
  }

  const skillsLock = path.join(projectRoot, '.agents', 'skills-lock.json');
  const rootSkillsLock = path.join(projectRoot, 'skills-lock.json');
  const lockPath = fs.existsSync(skillsLock) ? skillsLock : fs.existsSync(rootSkillsLock) ? rootSkillsLock : null;
  if (lockPath) {
    try {
      const parsed = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
      if (parsed?.schemaVersion === 1 && parsed.hub && parsed.files) {
        notes.push(`skills-lock.json: synced ${parsed.syncedShortCommit || 'unknown'} (${Object.keys(parsed.files).length} files)`);
        syncNotices.push(...checkHubSpokeSyncFast(projectRoot, parsed));
      } else {
        const count = Object.keys(parsed.skills || {}).length;
        notes.push(`skills-lock.json: ${count} pinned third-party skills`);
      }
    } catch {
      notes.push('skills-lock.json: invalid JSON');
    }
  }
  return { notes, syncNotices };
}

const MEMORY_INDEX_MAX_LINES = 150;

function isHandoffActive(raw) {
  if (!raw || !raw.trim()) return false;
  if (raw.includes('<!-- HANDOFF-TEMPLATE:')) {
    const stripped = raw
      .replace(/<!--[\s\S]*?-->/g, '')
      .replace(/^#.*$/gm, '')
      .trim();
    return stripped.length > 0;
  }
  const stripped = raw
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/^#.*$/gm, '')
    .trim();
  return stripped.length > 0;
}

function loadMemoryContext(projectRoot) {
  const out = [];

  const handoffPath = path.join(projectRoot, '.agents', 'local', 'HANDOFF.md');
  if (fs.existsSync(handoffPath)) {
    try {
      const raw = fs.readFileSync(handoffPath, 'utf8');
      if (isHandoffActive(raw)) {
        out.push(
          t('[MEMORY-HANDOFF: ACTIVE] There is an active handoff from the previous session in ".agents/local/HANDOFF.md". Read it BEFORE acting to resume the goal, touched files and exact next step.', '[MEMORY-HANDOFF: ACTIVE] Hay un handoff activo de la sesión anterior en ".agents/local/HANDOFF.md". Léelo ANTES de actuar para retomar el objetivo, archivos tocados y siguiente paso exacto.'),
        );
      }
    } catch {
      // Non-fatal
    }
  }

  const localMemPath = path.join(projectRoot, '.agents', 'local', 'MEMORY.local.md');
  if (fs.existsSync(localMemPath)) {
    try {
      const st = fs.statSync(localMemPath);
      if (st.isFile() && st.size > 0) {
        out.push(
          t(`[MEMORY-LOCAL] ".agents/local/MEMORY.local.md" exists (${st.size} bytes, gitignored). Read it if you need local notes for this machine.`, `[MEMORY-LOCAL] Existe ".agents/local/MEMORY.local.md" (${st.size} bytes, gitignored). Consúltalo si necesitas notas locales de esta máquina.`),
        );
      }
    } catch {
      // Non-fatal
    }
  }

  const memIndexPath = path.join(projectRoot, '.agents', 'memory', 'MEMORY.md');
  if (fs.existsSync(memIndexPath)) {
    try {
      const raw = fs.readFileSync(memIndexPath, 'utf8').replace(/\r\n/g, '\n');
      const indexLines = raw.split('\n');
      const truncated = indexLines.length > MEMORY_INDEX_MAX_LINES;
      const body = (truncated ? indexLines.slice(0, MEMORY_INDEX_MAX_LINES) : indexLines).join('\n').trim();
      if (body) {
        out.push('[PROJECT MEMORY INDEX: .agents/memory/MEMORY.md]');
        out.push(body);
        if (truncated) {
          out.push(
            t(`[MEMORY-WARN] .agents/memory/MEMORY.md has ${indexLines.length} lines (limit: ${MEMORY_INDEX_MAX_LINES}). Content truncated; prune it or move details to .agents/memory/topics/*.md (rule: memory-index-line-limit).`, `[MEMORY-WARN] .agents/memory/MEMORY.md tiene ${indexLines.length} líneas (límite: ${MEMORY_INDEX_MAX_LINES}). Contenido truncado; poda o mueve detalles a .agents/memory/topics/*.md (regla: memory-index-line-limit).`),
          );
        }
      }
    } catch {
      // Non-fatal
    }
  }

  return out;
}

export function buildSessionMessage(projectRoot, manifest) {
  const lines = [
    '[AGENT-SKILLS COMPLIANCE LAYER: ACTIVE — BLOCKING MODE]',
    'Hooks in .agents/hooks/ are active and will BLOCK file edits until required domain docs are read in this session.',
    'Triage: classify Tier 0 (Read-Only) / Tier 1 (ODD Inline) / Tier 2 (Feature Spec) / Tier 3 (Full SDD) before editing or creating specs.',
    'Workflow: (1) Read requiredReads for global + target domains BEFORE editing; (2) Fix all audit-rules.mjs findings before finishing.',
    'Domains & requiredReads:',
  ];
  for (const [domain, cfg] of Object.entries(manifest.domains || {})) {
    const reads = (cfg.requiredReads || []).filter((r) => fs.existsSync(path.join(projectRoot, r)));
    if (reads.length > 0) {
      lines.push(`- ${domain}: ${reads.join(', ')}`);
    }
  }
  const { notes, syncNotices } = checkLockPassive(projectRoot);
  if (notes.length > 0) {
    lines.push(`Sync status (passive): ${notes.join(' | ')}`);
  }
  for (const notice of syncNotices) {
    lines.push(notice);
  }
  const memoryLines = loadMemoryContext(projectRoot);
  if (memoryLines.length > 0) {
    lines.push('', ...memoryLines);
  }
  return lines.join('\n');
}

function main() {
  const ev = parseHookEvent();
  const manifest = loadManifest(ev.projectRoot);
  const msg = buildSessionMessage(ev.projectRoot, manifest);
  emitContext(ev.harness, msg);
}

if (import.meta.url === `file://${process.argv[1]?.replace(/\\/g, '/')}` || process.argv[1]?.endsWith('session-start.mjs')) {
  main();
}
