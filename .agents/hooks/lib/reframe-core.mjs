// Shared part of the craft steps of Read-Before-Write (video-prod.mjs, game-reframe.mjs, app-reframe.mjs): size of an edit, session
// unlock, modes and message. Each domain only decides which files are its own and which lexicon section fits.
import fs from 'node:fs';
import path from 'node:path';
import { t } from './lang.mjs';

const DEFAULT_MIN_LINES = 25;
export const TEST_FILE = /(^|\/)(tests?|__tests__)\/|\.(test|spec)\.[^/]+$|(^|\/)(test_[^/]+|[^/]+_test|conftest)\.[^/.]+$/i;

export function listNames(dir) {
  try {
    return fs.readdirSync(dir);
  } catch {
    return [];
  }
}

export function readText(file) {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return '';
  }
}

export function npmDependencies(file) {
  try {
    const pkg = JSON.parse(readText(file));
    return Object.keys({ ...pkg.dependencies, ...pkg.devDependencies, ...pkg.peerDependencies });
  } catch {
    return [];
  }
}

/** Folders from the target file up to the project root ('.'), so a monorepo package does not mark its siblings. */
export function ancestorDirs(rel) {
  const dirs = [];
  for (let dir = path.posix.dirname(rel); ; dir = path.posix.dirname(dir)) {
    dirs.push(dir);
    if (dir === '.') return dirs;
  }
}

/** Lowercase words of a file name without extension: "PlayerHUD" -> player, hud. */
export function nameWords(rel) {
  const base = path.posix.basename(rel).replace(/\.[^.]+$/, '');
  return (base.match(/[A-Z]+(?![a-z])|[A-Z]?[a-z]+/g) || []).map((w) => w.toLowerCase());
}

function toLines(text) {
  const lf = String(text ?? '').replace(/\r\n?/g, '\n').replace(/\n$/, '');
  return lf ? lf.split('\n') : [];
}

/** Lines of `after` that are not in `before`: context repeated in an edit does not count. */
function countChanged(before, after) {
  const left = new Map();
  for (const line of toLines(before)) left.set(line, (left.get(line) || 0) + 1);
  let changed = 0;
  for (const line of toLines(after)) {
    const n = left.get(line) || 0;
    if (n > 0) left.set(line, n - 1);
    else changed += 1;
  }
  return changed;
}

const firstString = (obj, keys) => keys.map((k) => obj?.[k]).find((v) => typeof v === 'string');
const toolInput = (payload) => payload?.tool_input || payload?.toolInput || payload?.input || payload?.arguments || {};
const wholeText = (input) => firstString(input, ['content', 'contents', 'CodeContent', 'file_text']);
const editList = (input) => [input.edits, input.ReplacementChunks, input.replacements].find(Array.isArray) || [input];
const newText = (edit) => firstString(edit, ['new_string', 'newString', 'new_str', 'ReplacementContent', 'code_edit', 'new_source']);

/** New or modified lines of a write call on an existing file, for the payloads of every wired client. */
export function countModifiedLines(payload = {}, currentText = '') {
  const input = toolInput(payload);
  const whole = wholeText(input);
  if (whole !== undefined) return countChanged(currentText, whole);
  let total = 0;
  for (const edit of editList(input)) {
    const before = firstString(edit, ['old_string', 'oldString', 'old_str', 'TargetContent']) || '';
    const everywhere = edit?.replace_all || edit?.replaceAll || edit?.allow_multiple || edit?.AllowMultiple;
    const times = everywhere && before ? Math.max(1, currentText.split(before).length - 1) : 1;
    total += countChanged(before, newText(edit) || '') * times;
  }
  return total;
}

/** A call without any text cannot create a file. */
function carriesText(payload) {
  const input = toolInput(payload);
  return wholeText(input) !== undefined || editList(input).some((e) => newText(e) !== undefined);
}

/**
 * Applies the three-scenario rule to a file that `domain` owns (craft-router.mjs). `domain`: { name, skill, lexicon, env: { mode, minLines, skip }, isOwnFile(root, rel),
 * anchorFor(rel) }. Returns null when the write may continue, or { mode: 'block' | 'warn', reason }.
 */
export function checkReframe(domain, ev, rel, state, env = process.env) {
  const { name, skill, lexicon } = domain;
  const mode = ['warn', 'off'].includes(env[domain.env.mode]) ? env[domain.env.mode] : 'block';
  if (mode === 'off' || env[domain.env.skip] === '1') return null;
  if (!fs.existsSync(path.join(ev.projectRoot, skill))) return null;
  // Any read of SKILL.md or any file inside its references/ folder unlocks the domain for this session.
  const reads = state?.reads || {};
  const refsPrefix = `${path.posix.dirname(skill)}/references/`;
  const readKeys = Object.keys(reads).map((k) => k.replace(/\\/g, '/').toLowerCase());
  if ([skill, lexicon].some((f) => reads[f] || reads[f.toLowerCase()]) || readKeys.some((k) => k.startsWith(refsPrefix.toLowerCase()))) return null;

  const abs = path.join(ev.projectRoot, rel);
  const isNew = !fs.existsSync(abs);
  let lines = 0;
  if (isNew) {
    if (!carriesText(ev.payload)) return null;
  } else {
    const wanted = env[domain.env.minLines] || '';
    lines = countModifiedLines(ev.payload, readText(abs));
    if (lines < (/^[1-9]\d*$/.test(wanted) ? Number(wanted) : DEFAULT_MIN_LINES)) return null;
  }

  const anchors = [...new Set([isNew ? '#presets' : null, domain.anchorFor(rel)].filter(Boolean))].join(' + ') || '#presets';
  const label = mode === 'warn' ? t('WARNING', 'AVISO') : t('BLOCKED', 'BLOQUEADO');
  const why = isNew ? t('new file', 'archivo nuevo') : t(`large change, ${lines} lines`, `cambio grande, ${lines} líneas`);
  const reason = t(
    `${label} [${name} | ${why}]: Before writing "${rel}", read ${skill} (once per session). Suggested section: ${anchors} in ${lexicon}.`,
    `${label} [${name} | ${why}]: Antes de escribir "${rel}", lee ${skill} (una vez por sesión). Sección sugerida: ${anchors} en ${lexicon}.`,
  );
  return { mode, reason };
}
