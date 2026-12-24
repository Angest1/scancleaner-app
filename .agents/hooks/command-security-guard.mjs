#!/usr/bin/env node
// PreToolUse / BeforeTool / beforeShellExecution security guard:
// 1. Destructive commands -> ALWAYS block (exit 2) in lite, standard and factory (bypass: PINGELO_ALLOW_DESTRUCTIVE=1).
// 2. Dependency guard -> checks package installs & manifest dep edits against plan.json allowedDependencies
//    (lite: off, standard: warn, factory: block; override: PINGELO_DEP_GUARD_MODE=off|warn|block).
import fs from 'node:fs';
import path from 'node:path';
import { emitBlock, parseHookEvent } from './lib/harness.mjs';
import { evaluateCommandSecurity } from './lib/command-security.mjs';

function resolveTargetRoot(payload) {
  const start = path.resolve(payload.cwd || payload.workspace_roots?.[0] || payload.workspacePaths?.[0] || process.cwd());
  let cur = start;
  while (true) {
    if (
      fs.existsSync(path.join(cur, '.agents', 'hooks', 'manifest.json')) ||
      fs.existsSync(path.join(cur, 'plan.json')) ||
      fs.existsSync(path.join(cur, '.git'))
    ) {
      return cur;
    }
    const parent = path.dirname(cur);
    if (parent === cur) return start;
    cur = parent;
  }
}

function main() {
  const ev = parseHookEvent();
  ev.projectRoot = resolveTargetRoot(ev.payload);
  const decision = evaluateCommandSecurity(ev);
  if (!decision) return;
  if (decision.action === 'block') {
    emitBlock(ev.harness, decision.reason);
  }
  const hookEventName = ev.payload.hook_event_name || ev.payload.hookEventName || 'PreToolUse';
  process.stdout.write(
    JSON.stringify({
      systemMessage: decision.reason,
      hookSpecificOutput: { hookEventName, additionalContext: decision.reason },
    }) + '\n',
  );
}

if (process.argv[1]?.endsWith('command-security-guard.mjs')) {
  main();
}
