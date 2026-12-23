#!/usr/bin/env node
import { emitBlock, loadManifest, parseHookEvent } from './lib/harness.mjs';
import {
  collectDomainRequirements,
  isIgnored,
  matchesAny,
  normalizePath,
  resolveDomains,
} from './lib/matcher.mjs';
import { isReadCurrent, readSessionState } from './lib/state.mjs';
import { checkCraftSkill } from './lib/craft-router.mjs';
import { guardHandoffWrite } from './lib/handoff-guard.mjs';
import { t } from './lib/lang.mjs';

export function evaluateGate(ev, manifest) {
  if (ev.toolName && ev.toolKind !== 'write') {
    return { allowed: true, reason: 'not-a-write-tool' };
  }
  if (!ev.paths.length) {
    return { allowed: true, reason: 'no-target-path' };
  }

  let state = null;
  let warning = null;

  for (const rawTarget of ev.paths) {
    const rel = normalizePath(rawTarget, ev.projectRoot);
    if (!rel) continue;
    if (isIgnored(rel, manifest)) continue;
    const isGateIncluded = matchesAny(rel, manifest.gateIncludedPatterns || []);
    if (!isGateIncluded && matchesAny(rel, manifest.gateExcludedPatterns || [])) continue;

    const domains = resolveDomains(rel, manifest);
    if (domains.length === 0) continue;

    if (!state) state = readSessionState(ev.projectRoot, ev.sessionId);
    const { requiredReads } = collectDomainRequirements(domains, manifest);
    const missing = [];
    for (const reqPath of requiredReads) {
      const check = isReadCurrent(ev.projectRoot, state, reqPath);
      if (!check.ok) {
        missing.push(check.reason === 'stale-sha256' ? `${reqPath} (modified since last read)` : reqPath);
      }
    }

    const reframe = checkCraftSkill(ev, rel, state);
    if (missing.length > 0) {
      let reason = t(`BLOCKED [Read-Before-Write | domains: ${domains.join(', ')}]: Before editing "${rel}" you must read these required files: ${missing.join(', ')}. Read them in full, then retry the edit.`, `BLOQUEADO [Read-Before-Write | dominios: ${domains.join(', ')}]: Antes de editar "${rel}", debes leer primero los siguientes archivos obligatorios: ${missing.join(', ')}. Léelos completos y luego reintenta la edición.`);
      // One message with everything to read, so the agent does not hit a second block on the retry.
      if (reframe?.mode === 'block') reason += `\n${reframe.reason}`;
      return { allowed: false, reason, domains, missing, target: rel };
    }
    if (reframe?.mode === 'block') {
      return { allowed: false, reason: reframe.reason, domains, missing, target: rel };
    }
    if (reframe) warning ??= reframe.reason;
  }

  return warning ? { allowed: true, warning } : { allowed: true };
}

function main() {
  const ev = parseHookEvent();
  const manifest = loadManifest(ev.projectRoot);
  const result = evaluateGate(ev, manifest);
  if (!result.allowed) {
    emitBlock(ev.harness, result.reason);
  }
  if (ev.toolKind === 'write') {
    const handoffBlock = guardHandoffWrite(ev);
    if (handoffBlock) emitBlock(ev.harness, handoffBlock);
  }
  if (result.warning) {
    const hookEventName = ev.payload.hook_event_name || 'PreToolUse';
    process.stdout.write(
      JSON.stringify({ systemMessage: result.warning, hookSpecificOutput: { hookEventName, additionalContext: result.warning } }) + '\n',
    );
  }
}

if (process.argv[1]?.endsWith('gate-reads.mjs')) {
  main();
}
