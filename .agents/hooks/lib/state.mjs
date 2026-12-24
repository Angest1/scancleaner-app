import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { normalizePath } from './matcher.mjs';

export const STATE_TTL_MS = 24 * 60 * 60 * 1000;
export const WORKSPACE_READS_TTL_MS = 4 * 60 * 60 * 1000;

export function getStateDir(projectRoot) {
  return path.join(projectRoot, '.agents', '.state');
}

function getWorkspaceReadsPath(projectRoot) {
  return path.join(getStateDir(projectRoot), 'workspace-reads.json');
}

function readWorkspaceReads(projectRoot, nowMs = Date.now()) {
  const file = getWorkspaceReadsPath(projectRoot);
  if (!fs.existsSync(file)) return {};
  try {
    const stat = fs.statSync(file);
    if (nowMs - stat.mtimeMs > WORKSPACE_READS_TTL_MS) return {};
    const parsed = JSON.parse(fs.readFileSync(file, 'utf8'));
    return parsed && typeof parsed === 'object' && parsed.reads && typeof parsed.reads === 'object' ? parsed.reads : {};
  } catch {
    return {};
  }
}

const CRAFT_SKILL_RE = /(?:^|\/)\.agents\/skills\/(?:reframe-game|reframe-app|video-prod)\//i;

function recordWorkspaceRead(projectRoot, key, entry) {
  if (CRAFT_SKILL_RE.test(entry?.path || key)) return;
  try {
    const dir = getStateDir(projectRoot);
    fs.mkdirSync(dir, { recursive: true });
    const file = getWorkspaceReadsPath(projectRoot);
    const reads = { ...readWorkspaceReads(projectRoot), [key]: entry };
    const tmp = `${file}.${process.pid}.${Date.now()}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify({ updatedAt: new Date().toISOString(), reads }, null, 2) + '\n', 'utf8');
    fs.renameSync(tmp, file);
  } catch {
    // Non-fatal shared cache for subagents.
  }
}

export function sanitizeSessionId(sessionId) {
  const raw = String(sessionId || 'default').trim();
  const cleaned = raw.replace(/[^a-zA-Z0-9._-]/g, '_').slice(0, 80);
  return cleaned || 'default';
}

export function getSessionFilePath(projectRoot, sessionId) {
  return path.join(getStateDir(projectRoot), `session-${sanitizeSessionId(sessionId)}.json`);
}

export function computeNormalizedHash(content) {
  const lf = String(content).replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  return crypto.createHash('sha256').update(lf, 'utf8').digest('hex');
}

export function hashFileLf(absPath) {
  if (!fs.existsSync(absPath)) return null;
  const stat = fs.statSync(absPath);
  if (!stat.isFile()) return null;
  const raw = fs.readFileSync(absPath, 'utf8');
  return computeNormalizedHash(raw);
}

export function pruneExpiredSessions(projectRoot, ttlMs = STATE_TTL_MS, nowMs = Date.now()) {
  const dir = getStateDir(projectRoot);
  if (!fs.existsSync(dir)) return 0;
  let removed = 0;
  for (const entry of fs.readdirSync(dir)) {
    if (!entry.startsWith('session-') || !entry.endsWith('.json')) continue;
    const full = path.join(dir, entry);
    try {
      const stat = fs.statSync(full);
      if (nowMs - stat.mtimeMs > ttlMs) {
        fs.unlinkSync(full);
        removed += 1;
      }
    } catch {
      // Ignore concurrent deletion races
    }
  }
  return removed;
}

export function readSessionState(projectRoot, sessionId) {
  const shared = process.env.PINGELO_SHARE_SUBAGENT_READS === '0' ? {} : readWorkspaceReads(projectRoot);
  const file = getSessionFilePath(projectRoot, sessionId);
  if (!fs.existsSync(file)) {
    return {
      sessionId: sanitizeSessionId(sessionId),
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      reads: { ...shared },
    };
  }
  try {
    const parsed = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (parsed && typeof parsed === 'object' && parsed.reads && typeof parsed.reads === 'object') {
      return { ...parsed, reads: { ...shared, ...parsed.reads } };
    }
  } catch {
    // Corrupted state recovers cleanly to empty state
  }
  return {
    sessionId: sanitizeSessionId(sessionId),
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    reads: { ...shared },
  };
}

export function writeSessionState(projectRoot, sessionId, state) {
  const dir = getStateDir(projectRoot);
  fs.mkdirSync(dir, { recursive: true });
  pruneExpiredSessions(projectRoot);
  const file = getSessionFilePath(projectRoot, sessionId);
  const next = {
    ...state,
    sessionId: sanitizeSessionId(sessionId),
    updatedAt: new Date().toISOString(),
  };
  const tmp = `${file}.${process.pid}.${Date.now()}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(next, null, 2) + '\n', 'utf8');
  fs.renameSync(tmp, file);
  return file;
}

export function recordRead(projectRoot, sessionId, targetPath) {
  const rel = normalizePath(targetPath, projectRoot);
  if (!rel || path.isAbsolute(rel)) return null;
  const abs = path.join(projectRoot, rel);
  const sha256 = hashFileLf(abs);
  if (!sha256) return null;
  const state = readSessionState(projectRoot, sessionId);
  const key = process.platform === 'win32' ? rel.toLowerCase() : rel;
  const entry = {
    path: rel,
    sha256,
    readAt: new Date().toISOString(),
  };
  state.reads[key] = entry;
  writeSessionState(projectRoot, sessionId, state);
  if (process.env.PINGELO_SHARE_SUBAGENT_READS !== '0') {
    recordWorkspaceRead(projectRoot, key, entry);
  }
  return { path: rel, sha256 };
}

export function isReadCurrent(projectRoot, sessionState, requiredRelPath) {
  const rel = normalizePath(requiredRelPath, projectRoot);
  const abs = path.join(projectRoot, rel);
  const diskHash = hashFileLf(abs);
  if (!diskHash) {
    return { exists: false, ok: true, reason: 'missing-on-disk' };
  }
  const key = process.platform === 'win32' ? rel.toLowerCase() : rel;
  const entry = sessionState?.reads?.[key] || sessionState?.reads?.[rel];
  if (!entry) {
    return { exists: true, ok: false, reason: 'unread', path: rel };
  }
  if (entry.sha256 !== diskHash) {
    return { exists: true, ok: false, reason: 'stale-sha256', path: rel };
  }
  return { exists: true, ok: true, reason: 'current', path: rel };
}
