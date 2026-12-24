import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { resolveSessionId } from './harness.mjs';
import { readSessionState, writeSessionState } from './state.mjs';

// The text of the line, not its number: an edit above a finding must not make it look new.
function fingerprint(projectRoot, finding) {
  let text = '';
  try {
    text = (fs.readFileSync(path.join(projectRoot, finding.file), 'utf8').split(/\r?\n/)[finding.line - 1] || '').trim();
  } catch {
    // File gone since the audit: rule and path still identify the finding
  }
  return crypto.createHash('sha256').update(`${finding.file}\n${finding.ruleId}\n${text}`).digest('hex').slice(0, 16);
}

/** End-of-turn events: Stop (Claude Code, Codex, Antigravity), stop (Cursor), AfterAgent (Gemini CLI). */
export function isStopEvent(payload = {}) {
  const name = payload.hook_event_name || payload.hookEventName || payload.event || '';
  return ['stop', 'subagentstop', 'afteragent'].includes(String(name).toLowerCase());
}

/** True when a Stop hook already continued this turn, in the words of each provider. */
export function alreadyContinued(payload = {}) {
  return (
    payload.stop_hook_active === true || // Claude Code, Codex, Gemini CLI
    payload.stopHookActive === true ||
    payload.continuationActive === true || // Antigravity
    Number(payload.loop_count ?? payload.loopCount ?? 0) > 0 // Cursor: no limit of its own for hooks imported from .claude
  );
}

// Without a session id the fallback carries the parent pid, which changes on every call: drop it.
function stopSessionId(payload, projectRoot) {
  return resolveSessionId(payload, projectRoot).replace(/^(ws-[0-9a-f]{12})-\d+$/, '$1');
}

/**
 * Decides whether a Stop hook may block. Every block costs a full model turn, so it blocks at most once
 * per turn (`alreadyContinued`) and only for errors this session has not been told about yet.
 * Returns the errors to report; an empty list means the turn may end. The pre-commit hook still blocks all.
 */
export function errorsToReportOnStop(projectRoot, payload, errors) {
  if (alreadyContinued(payload)) return [];
  const sessionId = stopSessionId(payload, projectRoot);
  const state = readSessionState(projectRoot, sessionId);
  const reported = new Set(Array.isArray(state.reportedErrors) ? state.reportedErrors : []);
  const current = errors.map((finding) => ({ finding, id: fingerprint(projectRoot, finding) }));
  const fresh = current.filter(({ id }) => !reported.has(id)).map(({ finding }) => finding);
  const next = [...new Set(current.map(({ id }) => id))];
  if (fresh.length > 0 || next.length !== reported.size) {
    try {
      writeSessionState(projectRoot, sessionId, { ...state, reportedErrors: next });
    } catch {
      // What cannot be recorded would be reported forever by a provider without a loop flag: let the turn end
      return [];
    }
  }
  return fresh;
}
