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

/**
 * Decides whether a Stop hook may block. Every block costs a full model turn, so it blocks at most once
 * per turn (`stop_hook_active`) and only for errors this session has not been told about yet.
 * Returns the errors to report; an empty list means the turn may end. The pre-commit hook still blocks all.
 */
export function errorsToReportOnStop(projectRoot, payload, errors) {
  if (payload.stop_hook_active === true) return [];
  const sessionId = resolveSessionId(payload, projectRoot);
  const state = readSessionState(projectRoot, sessionId);
  const reported = new Set(Array.isArray(state.reportedErrors) ? state.reportedErrors : []);
  const current = errors.map((finding) => ({ finding, id: fingerprint(projectRoot, finding) }));
  const fresh = current.filter(({ id }) => !reported.has(id)).map(({ finding }) => finding);
  const next = [...new Set(current.map(({ id }) => id))];
  if (fresh.length > 0 || next.length !== reported.size) {
    try {
      writeSessionState(projectRoot, sessionId, { ...state, reportedErrors: next });
    } catch {
      // Without state the next turn may repeat the report once; stop_hook_active still prevents a loop
    }
  }
  return fresh;
}
