#!/usr/bin/env node
import { parseHookEvent } from './lib/harness.mjs';
import { recordRead } from './lib/state.mjs';

export function runTrackReads(ev) {
  if (ev.toolName && ev.toolKind !== 'read') {
    return { recorded: [] };
  }
  const recorded = [];
  for (const p of ev.paths) {
    const rec = recordRead(ev.projectRoot, ev.sessionId, p);
    if (rec) recorded.push(rec);
  }
  return { recorded };
}

function main() {
  const ev = parseHookEvent();
  runTrackReads(ev);
}

if (process.argv[1]?.endsWith('track-reads.mjs')) {
  main();
}
