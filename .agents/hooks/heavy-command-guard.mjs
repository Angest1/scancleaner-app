#!/usr/bin/env node
// PreToolUse guard for shell commands (OPS-06). It never blocks: a heavy command that breaks
// the machine budget is turned into a confirmation prompt (Claude Code) or a visible warning.
import { parseHookEvent } from './lib/harness.mjs';
import { evaluateCommand, formatAdvice, loadBudget, measureResources } from './lib/machine-budget.mjs';
import { backupHandoff, commandTouchesHandoff } from './lib/handoff-guard.mjs';

const SHELL_TOOLS = new Set(['Bash', 'PowerShell', 'run_shell_command', 'shell', 'Shell', 'run_terminal_cmd']);

export function extractCommand(payload = {}) {
  const input = payload.tool_input || payload.toolInput || payload.input || {};
  return String(input.command || payload.command || '').trim();
}

export function decide(ev, budget, resources) {
  if (budget.mode === 'off') return null;
  if (ev.toolName && !SHELL_TOOLS.has(ev.toolName) && ev.payload.hook_event_name !== 'beforeShellExecution') return null;
  const command = extractCommand(ev.payload);
  const res = evaluateCommand(command, budget, resources());
  if (!res.heavy || res.reasons.length === 0) return null;
  return formatAdvice(res.reasons, budget);
}

function main() {
  const ev = parseHookEvent();
  // A shell command that rewrites the handoff cannot be inspected, but it still gets a backup first.
  if (commandTouchesHandoff(extractCommand(ev.payload))) {
    try {
      backupHandoff(ev.projectRoot);
    } catch {
      // A failed backup never blocks the command.
    }
  }
  const budget = loadBudget(ev.projectRoot);
  const advice = decide(ev, budget, () => measureResources(ev.projectRoot, budget));
  if (!advice) return;
  if (ev.harness === 'claude' && budget.mode === 'ask') {
    process.stdout.write(
      JSON.stringify({
        hookSpecificOutput: {
          hookEventName: 'PreToolUse',
          permissionDecision: 'ask',
          permissionDecisionReason: advice,
        },
      }) + '\n',
    );
    return;
  }
  process.stdout.write(JSON.stringify({ systemMessage: advice }) + '\n');
  process.stderr.write(advice + '\n');
}

if (process.argv[1]?.endsWith('heavy-command-guard.mjs')) {
  main();
}
