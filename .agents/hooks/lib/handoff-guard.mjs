import fs from 'node:fs';
import path from 'node:path';
import { MEMORY_SECRET_RE, PLACEHOLDER_RE } from '../rules/memory.mjs';
import { normalizePath } from './matcher.mjs';
import { t } from './lang.mjs';

// Handoff guard (MEM, OPS-04.17): the handoff is gitignored and cannot be regenerated, so every
// write gets a dated backup first, and a write that would store a secret is refused.
export const HANDOFF_REL = '.agents/local/HANDOFF.md';
export const BACKUP_DIR_REL = '.agents/local/handoff-respaldos';
export const KEEP_BACKUPS = 20;

export function targetsHandoff(paths, projectRoot) {
  return paths.some((p) => normalizePath(p, projectRoot) === HANDOFF_REL);
}

export function commandTouchesHandoff(command) {
  return /HANDOFF\.md/i.test(String(command || ''));
}

function stamp(now) {
  return now.toISOString().replace(/[:.]/g, '-');
}

export function backupHandoff(projectRoot, now = new Date()) {
  const src = path.join(projectRoot, HANDOFF_REL);
  if (!fs.existsSync(src) || fs.statSync(src).size === 0) return null;
  const dir = path.join(projectRoot, BACKUP_DIR_REL);
  fs.mkdirSync(dir, { recursive: true });
  const previous = fs.readdirSync(dir).filter((f) => /^HANDOFF-.*\.md$/.test(f)).sort();
  const last = previous[previous.length - 1];
  // Reads and repeated hooks must not push good backups out: skip a copy identical to the last one.
  if (last && fs.readFileSync(path.join(dir, last), 'utf8') === fs.readFileSync(src, 'utf8')) return null;
  const dest = path.join(dir, `HANDOFF-${stamp(now)}.md`);
  fs.copyFileSync(src, dest);
  const all = fs.readdirSync(dir).filter((f) => /^HANDOFF-.*\.md$/.test(f)).sort();
  for (const old of all.slice(0, Math.max(0, all.length - KEEP_BACKUPS))) {
    fs.rmSync(path.join(dir, old), { force: true });
  }
  return dest;
}

export function newContentFromPayload(payload = {}) {
  const input = payload.tool_input || payload.toolInput || payload.input || payload;
  const parts = [];
  for (const key of ['content', 'new_string', 'newString', 'new_str', 'CodeContent', 'ReplacementContent']) {
    if (typeof input[key] === 'string') parts.push(input[key]);
  }
  for (const list of [input.edits, input.ReplacementChunks]) {
    if (Array.isArray(list)) {
      for (const e of list) parts.push(String(e?.new_string ?? e?.ReplacementContent ?? ''));
    }
  }
  return parts.join('\n');
}

// Environment-style assignments (`ADMIN_PASSWORD=...`, `STRIPE_SECRET_KEY: ...`), which the memory rule's
// word-boundary pattern misses inside longer variable names.
const ENV_SECRET_RE = /\b[A-Z0-9_]*(?:PASSWORD|PASSWD|SECRET|TOKEN|API_KEY|APIKEY|PRIVATE_KEY)[A-Z0-9_]*\s*[:=]\s*['"]?[^\s'"<>{}$]{8,}/i;

export function findSecretLine(text) {
  const lines = String(text || '').split(/\r?\n/);
  for (let i = 0; i < lines.length; i += 1) {
    if (PLACEHOLDER_RE.test(lines[i])) continue;
    if (MEMORY_SECRET_RE.test(lines[i]) || ENV_SECRET_RE.test(lines[i])) return i + 1;
  }
  return 0;
}

// Returns a block reason, or null. Side effect: backs up the current handoff.
export function guardHandoffWrite(ev, now = new Date()) {
  if (!targetsHandoff(ev.paths || [], ev.projectRoot)) return null;
  const line = findSecretLine(newContentFromPayload(ev.payload));
  if (line) {
    return t(`BLOCKED [no secrets in the handoff | memory-protocol]: the write to ${HANDOFF_REL} carries a possible secret (line ${line} of the new text). Name the secret and where it is configured, never its value, and retry.`, `BLOQUEADO [handoff sin secretos | memory-protocol]: la escritura en ${HANDOFF_REL} trae un posible secreto (línea ${line} del texto nuevo). Nombra el secreto y dónde está configurado, nunca su valor, y reintenta.`);
  }
  backupHandoff(ev.projectRoot, now);
  return null;
}
