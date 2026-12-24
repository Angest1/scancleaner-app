// Smart terminal log cleaner, secret redactor, raw-log manager (24h TTL) and tool-specific error extractor.
// Standard library only (Node.js 20+).
import fs from 'node:fs';
import path from 'node:path';

export const DEFAULT_MAX_CHARS = 6000;
export const DEFAULT_TTL_HOURS = 24;
export const LOGS_DIR_REL = '.pingelo-cache/logs';

// CSI, OSC and single-char ANSI escape sequences.
const ANSI_RE = /(?:\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b\[[0-?]*[ -/]*[@-~]|\x1b[@-Z\\-_])/g;

const REDACT = '[REDACTED:SECRET]';
const SECRET_PATTERNS = [
  /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----/g,
  /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/g,
  /\b(?:gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,})\b/g,
  /\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{16,}\b/g,
  /\bAIza[0-9A-Za-z_-]{30,}\b/g,
  /\bxox[baprs]-[0-9A-Za-z-]{10,}\b/g,
  /\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b/g,
  /\b((?:postgres(?:ql)?|mongodb(?:\+srv)?|redis|rediss|mysql|mariadb|amqp|amqps):\/\/[^/\s:@]+:)([^@\s]+)(@)/gi,
  /\b([A-Z0-9_]*(?:API_KEY|SECRET|TOKEN|PASSWORD|PRIVATE_KEY)\s*[:=]\s*['"]?)([^\s'"`,;]{6,})(['"]?)/gi,
];

/** Fail-closed secret redaction applied to BOTH trimmed summaries and `.raw.log` files. */
export function redactSecrets(text) {
  let out = String(text ?? '');
  for (const re of SECRET_PATTERNS) {
    out = out.replace(re, (...args) => {
      if (args.length >= 6 && typeof args[1] === 'string' && typeof args[3] === 'string') {
        return `${args[1]}${REDACT}${args[3]}`;
      }
      return REDACT;
    });
  }
  return out;
}

/** Strips ANSI escapes and collapses carriage-return (`\r`) progress bar overwrites. */
export function normalizeTerminalOutput(raw) {
  const noAnsi = String(raw ?? '').replace(ANSI_RE, '').replace(/\r\n/g, '\n');
  const lines = noAnsi.split('\n').map((line) => {
    if (!line.includes('\r')) return line;
    const parts = line.split('\r');
    for (let i = parts.length - 1; i >= 0; i -= 1) {
      if (parts[i].trim() !== '') return parts[i];
    }
    return parts[parts.length - 1] || '';
  });
  return redactSecrets(lines.join('\n'));
}

function cmdSlug(command) {
  return String(command || 'cmd')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 32) || 'cmd';
}

function timestampSlug(now) {
  const d = new Date(now);
  const pad = (n) => String(n).padStart(2, '0');
  return `${d.getUTCFullYear()}${pad(d.getUTCMonth() + 1)}${pad(d.getUTCDate())}-${pad(d.getUTCHours())}${pad(d.getUTCMinutes())}${pad(d.getUTCSeconds())}`;
}

/** Non-blocking purge of `.raw.log` files older than TTL hours. */
export function purgeExpiredRawLogs(rootDir, { ttlHours = DEFAULT_TTL_HOURS, now = Date.now() } = {}) {
  try {
    const dir = path.join(rootDir, LOGS_DIR_REL);
    if (!fs.existsSync(dir)) return 0;
    const cutoff = now - ttlHours * 3600_000;
    let purged = 0;
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (!entry.isFile() || !entry.name.endsWith('.raw.log')) continue;
      const full = path.join(dir, entry.name);
      try {
        if (fs.statSync(full).mtimeMs < cutoff) {
          fs.rmSync(full, { force: true });
          purged += 1;
        }
      } catch {
        // Ignore race.
      }
    }
    return purged;
  } catch {
    return 0;
  }
}

export function saveRawLog(rootDir, command, normalizedText, { now = Date.now(), ttlHours } = {}) {
  const envTtl = Number(process.env.PINGELO_RAW_LOG_TTL_HOURS);
  const effectiveTtl = Number.isFinite(ttlHours) ? ttlHours : (Number.isFinite(envTtl) && envTtl > 0 ? envTtl : DEFAULT_TTL_HOURS);
  const cacheDir = path.join(rootDir, '.pingelo-cache');
  const logsDir = path.join(cacheDir, 'logs');
  fs.mkdirSync(logsDir, { recursive: true });
  const marker = path.join(cacheDir, '.gitignore');
  if (!fs.existsSync(marker)) fs.writeFileSync(marker, '*\n', 'utf8');

  purgeExpiredRawLogs(rootDir, { ttlHours: effectiveTtl, now });

  const baseName = `${timestampSlug(now)}-${cmdSlug(command)}.raw.log`;
  let relPath = `${LOGS_DIR_REL}/${baseName}`;
  let absPath = path.join(logsDir, baseName);
  let seq = 1;
  while (fs.existsSync(absPath)) {
    const alt = `${timestampSlug(now)}-${cmdSlug(command)}-${seq}.raw.log`;
    relPath = `${LOGS_DIR_REL}/${alt}`;
    absPath = path.join(logsDir, alt);
    seq += 1;
  }
  fs.writeFileSync(absPath, normalizedText, 'utf8');
  return { relPath, absPath };
}

function detectToolFamily(command, text) {
  const cmd = String(command || '').toLowerCase();
  if (/\bdocker\b|\bbuildx\b|\bcompose\b/.test(cmd) || /^#\d+\s+(?:CACHED|ERROR|DONE|\[\d+\/\d+\])/m.test(text)) return 'docker';
  if (/\b(?:pytest|ruff|mypy|uv|python\d*|pip)\b/.test(cmd) || /=== FAILURES ===|Traceback \(most recent call last\):/.test(text)) return 'python';
  if (/\b(?:cargo|rustc)\b/.test(cmd) || /^error(?:\[E\d+\])?:/m.test(text) || /test result: FAILED/.test(text)) return 'rust';
  if (/\b(?:pnpm|npm|yarn|vitest|jest|tsc|next|node)\b/.test(cmd) || /\bTS\d{4}:|^FAIL\s+/m.test(text)) return 'js';
  return 'generic';
}

function extractDockerFailure(lines) {
  const errorIdx = lines.findIndex((l) => /ERROR\s+\[|failed to solve|^#\d+\s+ERROR\b|executor failed running/i.test(l));
  if (errorIdx < 0) return null;
  const stepMatch = lines[errorIdx].match(/^#(\d+)\b/);
  const picked = [];
  if (stepMatch) {
    const stepPrefix = `#${stepMatch[1]} `;
    const stepLines = lines.filter((l) => l.startsWith(stepPrefix));
    if (stepLines.length > 0) picked.push(...stepLines);
  }
  const start = Math.max(0, errorIdx - 12);
  const end = Math.min(lines.length, errorIdx + 26);
  const windowLines = lines.slice(start, end).filter((l) => !/^#\d+\s+CACHED\b/.test(l) && !/^#\d+\s+transferring\b/i.test(l));
  const merged = [...new Set([...picked, ...windowLines])];
  return merged.join('\n');
}

function extractJsFailure(lines) {
  const picked = [];
  const seen = new Set();
  const addRange = (from, to) => {
    for (let i = Math.max(0, from); i < Math.min(lines.length, to); i += 1) {
      if (!seen.has(i)) {
        seen.add(i);
        picked.push(lines[i]);
      }
    }
  };
  for (let i = 0; i < lines.length; i += 1) {
    const l = lines[i];
    if (/^\s*(?:FAIL\s+|×\s+|✕\s+|●\s+|AssertionError|TypeError:|ReferenceError:|SyntaxError:|Error:)/.test(l) || /\bTS\d{4}:/.test(l)) {
      addRange(i - 1, i + 12);
    } else if (/^\s*(?:Expected|Received|Test Files|Tests\s+)/.test(l)) {
      addRange(i, i + 4);
    }
  }
  return picked.length > 0 ? picked.join('\n') : null;
}

function extractPythonFailure(lines) {
  const start = lines.findIndex((l) => /^=+\s*(?:FAILURES|ERRORS)\s*=+/.test(l) || /^Traceback \(most recent call last\):/.test(l));
  if (start >= 0) {
    const tail = lines.slice(start);
    return tail.slice(0, 80).join('\n');
  }
  const errLines = lines.filter((l) => /^(?:E\s+|FAILED\s+|ERROR\s+|[\w./\\-]+:\d+:\d+:\s+[A-Z]\d+)/.test(l));
  return errLines.length > 0 ? errLines.slice(0, 60).join('\n') : null;
}

function extractRustFailure(lines) {
  const picked = [];
  const seen = new Set();
  const addRange = (from, to) => {
    for (let i = Math.max(0, from); i < Math.min(lines.length, to); i += 1) {
      if (!seen.has(i)) {
        seen.add(i);
        picked.push(lines[i]);
      }
    }
  };
  for (let i = 0; i < lines.length; i += 1) {
    if (/^(?:error(?:\[E\d+\])?:|thread '.+' panicked at|test result: FAILED|failures:)/.test(lines[i])) {
      addRange(i, i + 10);
    }
  }
  return picked.length > 0 ? picked.join('\n') : null;
}

function extractGenericFailure(lines) {
  const errIdx = lines.findIndex((l) => /\b(?:error|fatal|exception|failed|panic|traceback)\b/i.test(l));
  const blocks = [];
  if (errIdx >= 0) {
    blocks.push(...lines.slice(Math.max(0, errIdx - 15), Math.min(lines.length, errIdx + 16)));
  }
  const nonEmptyTail = lines.filter((l) => l.trim() !== '').slice(-20);
  if (blocks.length > 0) blocks.push('--- tail ---');
  blocks.push(...nonEmptyTail);
  return blocks.join('\n');
}

function clamp(text, maxChars) {
  if (text.length <= maxChars) return text;
  const notice = '\n[trimmed to maxChars]';
  return `${text.slice(0, Math.max(0, maxChars - notice.length))}${notice}`;
}

/**
 * Cleans, redacts, persists `.raw.log`, and returns a compact token-safe summary.
 */
export function trimCommandOutput({
  rootDir,
  command,
  exitCode,
  durationMs = 0,
  rawOutput = '',
  maxChars = DEFAULT_MAX_CHARS,
  now = Date.now(),
  ttlHours,
}) {
  const rawChars = String(rawOutput ?? '').length;
  const safeCommand = redactSecrets(command);
  const normalized = normalizeTerminalOutput(rawOutput);
  const { relPath } = saveRawLog(rootDir, safeCommand, normalized, { now, ttlHours });
  const lines = normalized.split('\n');
  const nonEmpty = lines.filter((l) => l.trim() !== '');
  const footer = `[raw log saved: ${relPath} — read specific line ranges if more context is needed; do not re-run command just to inspect output]`;

  let output;
  if (exitCode === 0) {
    const tail = nonEmpty.slice(-5);
    const savedPct = rawChars > 0 ? Math.max(0, Math.round((1 - (tail.join('\n').length + 180) / rawChars) * 100)) : 0;
    const body = [
      `EXIT 0 (${durationMs}ms): ${safeCommand}`,
      ...(tail.length > 0 ? tail : ['(no output)']),
      `[summary: ${rawChars} chars raw -> ~${savedPct}% reduced | raw log: ${relPath}]`,
    ].join('\n');
    output = clamp(body, Math.min(maxChars, 1200));
  } else {
    const family = detectToolFamily(safeCommand, normalized);
    let extracted = null;
    if (family === 'docker') extracted = extractDockerFailure(lines);
    else if (family === 'js') extracted = extractJsFailure(lines);
    else if (family === 'python') extracted = extractPythonFailure(lines);
    else if (family === 'rust') extracted = extractRustFailure(lines);
    if (!extracted) extracted = extractGenericFailure(lines);

    const header = `EXIT ${exitCode} (${durationMs}ms | ${family}): ${safeCommand}`;
    const room = Math.max(200, maxChars - header.length - footer.length - 4);
    const body = clamp(extracted, room);
    output = `${header}\n${body}\n${footer}`;
  }

  return {
    exitCode,
    durationMs,
    rawChars,
    trimmedChars: output.length,
    rawLogPath: relPath,
    output,
  };
}
