// Append-only local telemetry writer/reader for `.pingelo-cache/metrics.jsonl` (zero external deps).
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const METRICS_REL = '.pingelo-cache/metrics.jsonl';
const MAX_BYTES = 2 * 1024 * 1024;
const KEEP_LINES = 2000;

export function appendMetric(rootDir, entry) {
  try {
    const dir = path.join(rootDir, '.pingelo-cache');
    fs.mkdirSync(dir, { recursive: true });
    const marker = path.join(dir, '.gitignore');
    if (!fs.existsSync(marker)) fs.writeFileSync(marker, '*\n', 'utf8');
    const file = path.join(rootDir, METRICS_REL);
    const record = { ts: new Date().toISOString(), ...entry };
    fs.appendFileSync(file, `${JSON.stringify(record)}\n`, 'utf8');
    const st = fs.statSync(file);
    if (st.size > MAX_BYTES) {
      const lines = fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).slice(-KEEP_LINES);
      const tmp = `${file}.${process.pid}.${crypto.randomBytes(4).toString('hex')}.tmp`;
      fs.writeFileSync(tmp, `${lines.join('\n')}\n`, 'utf8');
      fs.renameSync(tmp, file);
    }
  } catch {
    // Non-blocking: metrics never fail an execution.
  }
}

export function readMetrics(rootDir) {
  const file = path.join(rootDir, METRICS_REL);
  if (!fs.existsSync(file)) return [];
  const out = [];
  for (const line of fs.readFileSync(file, 'utf8').split(/\r?\n/)) {
    if (!line.trim()) continue;
    try {
      out.push(JSON.parse(line));
    } catch {
      // Skip corrupt line.
    }
  }
  return out;
}

export function summarizeMetrics(rootDir) {
  const entries = readMetrics(rootDir);
  if (entries.length === 0) return null;
  const byKind = {};
  const durations = [];
  let totalRawChars = 0;
  let totalTrimmedChars = 0;
  let criticFails = 0;
  let criticPasses = 0;

  for (const e of entries) {
    const key = e.tool || e.event || 'unknown';
    byKind[key] = (byKind[key] || 0) + 1;
    if (typeof e.durationMs === 'number') durations.push(e.durationMs);
    if (typeof e.rawOutputChars === 'number') totalRawChars += e.rawOutputChars;
    if (typeof e.trimmedOutputChars === 'number') totalTrimmedChars += e.trimmedOutputChars;
    if (e.criticVerdict === 'FAIL') criticFails += 1;
    if (e.criticVerdict === 'PASS') criticPasses += 1;
  }
  durations.sort((a, b) => a - b);
  const p = (q) => durations.length ? durations[Math.min(durations.length - 1, Math.floor(durations.length * q))] : 0;
  const trimSavingsPct = totalRawChars > 0 ? Math.round(((totalRawChars - totalTrimmedChars) / totalRawChars) * 1000) / 10 : 0;

  return {
    totalEvents: entries.length,
    byKind,
    p50Ms: Math.round(p(0.5) * 10) / 10,
    p95Ms: Math.round(p(0.95) * 10) / 10,
    criticPasses,
    criticFails,
    totalRawChars,
    totalTrimmedChars,
    trimSavingsPct,
  };
}
