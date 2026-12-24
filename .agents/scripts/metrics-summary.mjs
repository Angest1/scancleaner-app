#!/usr/bin/env node
// Summarizes `.pingelo-cache/metrics.jsonl` cleanly for local review.
import path from 'node:path';
import { summarizeMetrics } from './lib/metrics.mjs';

const args = process.argv.slice(2);
const rootIdx = args.indexOf('--root');
const root = path.resolve(rootIdx >= 0 && args[rootIdx + 1] ? args[rootIdx + 1] : process.cwd());
const asJson = args.includes('--json');

const summary = summarizeMetrics(root);
if (!summary) {
  process.stdout.write(asJson ? 'null\n' : 'No metrics found in .pingelo-cache/metrics.jsonl\n');
  process.exit(0);
}
if (asJson) {
  process.stdout.write(`${JSON.stringify(summary, null, 2)}\n`);
  process.exit(0);
}

const byKind = Object.entries(summary.byKind).map(([k, v]) => `${k}=${v}`).join(', ');
process.stdout.write(
  [
    `Events:        ${summary.totalEvents} (${byKind})`,
    `Latency:       p50=${summary.p50Ms}ms p95=${summary.p95Ms}ms`,
    `Critic:        PASS=${summary.criticPasses} FAIL=${summary.criticFails}`,
    `Exec trimmer:  ${summary.totalRawChars} -> ${summary.totalTrimmedChars} chars (${summary.trimSavingsPct}% saved)`,
  ].join('\n') + '\n',
);
