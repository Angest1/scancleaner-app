#!/usr/bin/env node
// Interactive Stop / AfterAgent guard for autonomous multi-phase continuation.
// Active ONLY in `factory` profile when plan.json has pending/in_progress phases and no BLOCKED.md.
// Mandatory circuit breaker: max PINGELO_MAX_STOP_CONTINUATIONS (default 3) AND aborts if git diff did not change.
import { spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { findActivePlan, resolveRepoProfile } from './lib/detect-profile.mjs';
import { detectHarness, emitBlock, readStdinJson } from './lib/harness.mjs';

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

const STATE_REL = '.agents/.state/stop-guard-state.json';

function gitDiffHash(projectRoot) {
  const res = spawnSync('git', ['status', '--porcelain', '--', '.', ':!.agents/.state', ':!.pingelo-cache'], { cwd: projectRoot, encoding: 'utf8', windowsHide: true });
  const diff = spawnSync('git', ['diff', '--', '.', ':!.agents/.state', ':!.pingelo-cache'], { cwd: projectRoot, encoding: 'utf8', windowsHide: true, maxBuffer: 4 * 1024 * 1024 });
  const raw = `${res.stdout || ''}\n---\n${diff.stdout || ''}`;
  return crypto.createHash('sha256').update(raw).digest('hex').slice(0, 16);
}

function readState(projectRoot) {
  try {
    return JSON.parse(fs.readFileSync(path.join(projectRoot, STATE_REL), 'utf8'));
  } catch {
    return { count: 0, lastDiffHash: null };
  }
}

function writeState(projectRoot, state) {
  const abs = path.join(projectRoot, STATE_REL);
  fs.mkdirSync(path.dirname(abs), { recursive: true });
  fs.writeFileSync(abs, JSON.stringify(state, null, 2) + '\n', 'utf8');
}

export function evaluateStopGuard(projectRoot, payload = {}, env = process.env) {
  const profile = resolveRepoProfile(projectRoot, { env, writeCache: false });
  if (profile.effectiveProfile !== 'factory') {
    return { action: 'allow', reason: `profile=${profile.effectiveProfile}` };
  }
  if (fs.existsSync(path.join(projectRoot, 'BLOCKED.md'))) {
    return { action: 'allow', reason: 'blocked-md-present' };
  }
  const { active, rel, plan } = findActivePlan(projectRoot);
  if (!active || !plan) {
    return { action: 'allow', reason: 'no-active-plan' };
  }

  const maxContRaw = Number(env.PINGELO_MAX_STOP_CONTINUATIONS);
  const maxContinuations = Number.isFinite(maxContRaw) && maxContRaw >= 0 ? Math.floor(maxContRaw) : 3;
  const state = readState(projectRoot);
  const currentDiff = gitDiffHash(projectRoot);

  if (state.count >= maxContinuations) {
    return { action: 'allow', reason: 'circuit-breaker-max-continuations' };
  }
  if (state.count > 0 && state.lastDiffHash && state.lastDiffHash === currentDiff) {
    return { action: 'allow', reason: 'circuit-breaker-unchanged-diff' };
  }

  const nextPhase = plan.phases.find((p) => p && (p.status === 'in_progress' || p.status === 'pending'));
  const pendingCount = plan.phases.filter((p) => p && (p.status === 'pending' || p.status === 'in_progress')).length;
  const nextCount = state.count + 1;
  writeState(projectRoot, { count: nextCount, lastDiffHash: currentDiff, updatedAt: Date.now() });

  const reason = `CONTINUE [pingelo-stop-guard ${nextCount}/${maxContinuations}]: ${rel} still has ${pendingCount} pending phase(s) (next: ${nextPhase?.id || 'unknown'} — ${nextPhase?.title || ''}). Continue executing automatically without asking the user, or write BLOCKED.md if genuinely blocked.`;
  return { action: 'block', reason, count: nextCount, maxContinuations };
}

function main() {
  const payload = readStdinJson();
  const projectRoot = resolveTargetRoot(payload);
  const decision = evaluateStopGuard(projectRoot, payload, process.env);
  if (decision.action === 'block') {
    emitBlock(detectHarness(payload), decision.reason);
  }
}

if (process.argv[1]?.endsWith('pingelo-stop-guard.mjs')) {
  main();
}
