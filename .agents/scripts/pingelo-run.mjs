#!/usr/bin/env node
// Deterministic headless autonomous orchestrator (`git worktree` isolation, clean phase context,
// exec-trimmer verification gate, cold-context Critic, secret-scan pre-commit, circuit breaker).
// Zero external dependencies (Node.js 20+).
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { trimCommandOutput } from './lib/exec-trimmer.mjs';
import { appendMetric } from './lib/metrics.mjs';
import { buildCriticPrompt, buildGeneratorPrompt, invokeAdapter, parseCriticVerdict } from './lib/run-adapters.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));

const SECRET_DIFF_PATTERNS = [
  /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----/,
  /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/,
  /\b(?:gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,})\b/,
  /\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{16,}\b/,
  /\bAIza[0-9A-Za-z_-]{30,}\b/,
];

function parseCli(argv) {
  const opts = {
    plan: '',
    worktree: true,
    clean: '',
    from: '',
    generator: '',
    critic: '',
    criticMode: '',
    dryRun: false,
    cwd: process.cwd(),
  };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--plan' && argv[i + 1]) opts.plan = argv[++i];
    else if (a === '--worktree') opts.worktree = true;
    else if (a === '--no-worktree') opts.worktree = false;
    else if (a === '--clean' && argv[i + 1]) opts.clean = argv[++i];
    else if (a === '--from' && argv[i + 1]) opts.from = argv[++i];
    else if (a === '--generator' && argv[i + 1]) opts.generator = argv[++i];
    else if (a === '--critic' && argv[i + 1]) opts.critic = argv[++i];
    else if (a === '--critic-mode' && argv[i + 1]) opts.criticMode = argv[++i];
    else if (a === '--dry-run') opts.dryRun = true;
    else if (a === '--cwd' && argv[i + 1]) opts.cwd = path.resolve(argv[++i]);
  }
  return opts;
}

function git(cwd, args) {
  return spawnSync('git', args, { cwd, encoding: 'utf8', windowsHide: true });
}

function worktreePath(repoRoot, slug) {
  return path.join(repoRoot, '.pingelo-worktrees', slug);
}

export function cleanWorktree(repoRoot, slug) {
  const wt = worktreePath(repoRoot, slug);
  if (fs.existsSync(wt)) {
    git(repoRoot, ['worktree', 'remove', '--force', wt]);
    fs.rmSync(wt, { recursive: true, force: true });
  }
  git(repoRoot, ['worktree', 'prune']);
  return { cleaned: true, path: wt };
}

function ensureWorktree(repoRoot, slug) {
  const wt = worktreePath(repoRoot, slug);
  if (fs.existsSync(wt) && fs.existsSync(path.join(wt, '.git'))) {
    return wt;
  }
  fs.mkdirSync(path.dirname(wt), { recursive: true });
  const branch = `feat/${slug}`;
  const hasBranch = git(repoRoot, ['rev-parse', '--verify', branch]).status === 0;
  const res = hasBranch
    ? git(repoRoot, ['worktree', 'add', wt, branch])
    : git(repoRoot, ['worktree', 'add', '-b', branch, wt]);
  if (res.status !== 0) {
    throw new Error(`Failed to create git worktree (${branch}): ${res.stderr || res.stdout}`);
  }
  return wt;
}

function validatePlan(plan) {
  if (!plan || typeof plan !== 'object') throw new Error('plan.json must be a JSON object');
  if (typeof plan.slug !== 'string' || !plan.slug.trim()) throw new Error('plan.json requires a non-empty "slug"');
  if (!Array.isArray(plan.phases) || plan.phases.length === 0) throw new Error('plan.json requires a non-empty "phases" array');
  for (const p of plan.phases) {
    if (!p || typeof p.id !== 'string' || typeof p.status !== 'string') {
      throw new Error('Every phase in plan.json must have string "id" and "status"');
    }
  }
}

function writeJsonAtomic(file, obj) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const tmp = `${file}.${process.pid}.${Date.now()}.tmp`;
  fs.writeFileSync(tmp, `${JSON.stringify(obj, null, 2)}\n`, 'utf8');
  fs.renameSync(tmp, file);
}

/** Runs a verification shell command and trims output through exec-trimmer.mjs. */
function runVerifyCommand(workDir, cmdStr) {
  const start = Date.now();
  const isWin = process.platform === 'win32';
  const shell = isWin ? 'powershell.exe' : 'sh';
  const args = isWin ? ['-NoProfile', '-Command', cmdStr] : ['-c', cmdStr];
  const res = spawnSync(shell, args, {
    cwd: workDir,
    env: { ...process.env, PINGELO_EXECUTION_MODE: 'factory', NO_COLOR: '1' },
    encoding: 'utf8',
    windowsHide: true,
    maxBuffer: 8 * 1024 * 1024,
  });
  return trimCommandOutput({
    rootDir: workDir,
    command: cmdStr,
    exitCode: res.status ?? 1,
    durationMs: Date.now() - start,
    rawOutput: `${res.stdout || ''}\n${res.stderr || ''}`,
  });
}

function runRuntimeCheck(workDir, check) {
  if (!check || !check.url) return { ok: true, output: '' };
  const script = fs.existsSync(path.join(workDir, '.agents', 'scripts', 'runtime-verify.mjs'))
    ? path.join(workDir, '.agents', 'scripts', 'runtime-verify.mjs')
    : path.join(HERE, 'runtime-verify.mjs');
  const args = [script, '--url', check.url, '--json'];
  if (Array.isArray(check.routes) && check.routes.length > 0) args.push('--routes', check.routes.join(','));
  if (check.startCmd) args.push('--start-cmd', check.startCmd);
  if (check.timeoutMs) args.push('--timeout-ms', String(check.timeoutMs));
  const res = spawnSync(process.execPath, args, {
    cwd: workDir,
    env: { ...process.env, PINGELO_EXECUTION_MODE: 'factory' },
    encoding: 'utf8',
    windowsHide: true,
  });
  return { ok: res.status === 0, output: `${res.stdout || ''}${res.stderr || ''}` };
}

function hasStagedSecrets(workDir) {
  const diff = git(workDir, ['diff', '--cached', '--unified=0']).stdout || '';
  const added = diff.split('\n').filter((l) => l.startsWith('+') && !l.startsWith('+++')).join('\n');
  return SECRET_DIFF_PATTERNS.some((re) => re.test(added));
}

function updateHandoff(workDir, plan, phase, status) {
  const handoffPath = path.join(workDir, 'HANDOFF.md');
  fs.appendFileSync(handoffPath, `- [${new Date().toISOString()}] ${plan.slug} / ${phase.id}: ${status}\n`, 'utf8');
}

export function runAutonomousPlan(opts, hooks = {}) {
  const repoRoot = path.resolve(opts.cwd || process.cwd());
  if (opts.clean) return cleanWorktree(repoRoot, opts.clean);
  if (!opts.plan) throw new Error('Missing --plan <plan.json>');

  const absPlanPath = path.resolve(repoRoot, opts.plan);
  const relPlanPath = path.relative(repoRoot, absPlanPath).replace(/\\/g, '/');
  const plan = JSON.parse(fs.readFileSync(absPlanPath, 'utf8'));
  validatePlan(plan);

  const generator = opts.generator || plan.generatorAdapter || 'agy';
  const critic = opts.critic || plan.criticAdapter || 'none';
  const criticMode = opts.criticMode || plan.criticMode || 'critical';
  const maxRetries = Number.isFinite(plan.maxRetriesPerPhase) ? plan.maxRetriesPerPhase : 2;
  const maxCriticFixes = Number.isFinite(plan.maxCriticFixPasses) ? plan.maxCriticFixPasses : 1;

  const startIdx = opts.from
    ? Math.max(0, plan.phases.findIndex((p) => p.id === opts.from))
    : plan.phases.findIndex((p) => p.status === 'pending' || p.status === 'in_progress');

  if (opts.dryRun) {
    const pending = startIdx < 0 ? [] : plan.phases.slice(startIdx).filter((p) => p.status !== 'done');
    return {
      status: 'dry-run',
      slug: plan.slug,
      generator,
      critic,
      criticMode,
      worktree: opts.worktree ? worktreePath(repoRoot, plan.slug) : repoRoot,
      pendingPhases: pending.map((p) => ({ id: p.id, critical: Boolean(p.critical) })),
    };
  }
  if (startIdx < 0) return { status: 'already-done', slug: plan.slug, completedPhases: [] };

  const workDir = opts.worktree ? ensureWorktree(repoRoot, plan.slug) : repoRoot;
  const workPlanPath = opts.worktree && !relPlanPath.startsWith('..') ? path.join(workDir, relPlanPath) : absPlanPath;
  if (opts.worktree && workPlanPath !== absPlanPath && !fs.existsSync(workPlanPath)) {
    writeJsonAtomic(workPlanPath, plan);
  }

  const completedPhases = [];
  const baseSha = git(workDir, ['rev-parse', 'HEAD']).stdout.trim();

  for (let i = startIdx; i < plan.phases.length; i += 1) {
    const phase = plan.phases[i];
    if (phase.status === 'done') continue;
    const phaseStart = Date.now();
    phase.status = 'in_progress';
    writeJsonAtomic(workPlanPath, plan);

    let feedback = '';
    let verified = false;
    let totalRawChars = 0;
    let totalTrimmedChars = 0;
    let criticVerdict = 'SKIPPED';

    const runVerificationGate = () => {
      if (fs.existsSync(path.join(workDir, 'BLOCKED.md'))) {
        return { ok: false, blocked: true, error: 'Generator wrote BLOCKED.md' };
      }
      for (const cmdStr of phase.verifyCommands || []) {
        const res = runVerifyCommand(workDir, cmdStr);
        totalRawChars += res.rawChars;
        totalTrimmedChars += res.trimmedChars;
        if (res.exitCode !== 0) return { ok: false, blocked: false, error: res.output };
      }
      if (phase.runtimeCheck) {
        const rt = runRuntimeCheck(workDir, phase.runtimeCheck);
        if (!rt.ok) return { ok: false, blocked: false, error: `runtime-verify failed:\n${rt.output}` };
      }
      return { ok: true, blocked: false, error: '' };
    };

    for (let attempt = 1; attempt <= maxRetries + 1; attempt += 1) {
      const prompt = buildGeneratorPrompt(plan, phase, workDir, feedback);
      const gen = invokeAdapter({ adapter: generator, role: 'generator', prompt, workDir, phase, attempt, mockHandler: hooks.mockHandler });
      if (!gen.ok) {
        feedback = `Generator adapter failed: ${gen.output}`;
        continue;
      }
      const gate = runVerificationGate();
      if (gate.blocked) {
        appendMetric(workDir, { event: 'phase_blocked', slug: plan.slug, phase: phase.id, durationMs: Date.now() - phaseStart });
        return { status: 'blocked', slug: plan.slug, phase: phase.id, reason: gate.error, workDir };
      }
      if (gate.ok) {
        verified = true;
        break;
      }
      feedback = gate.error;
    }

    if (!verified) {
      appendMetric(workDir, { event: 'phase_failed', slug: plan.slug, phase: phase.id, durationMs: Date.now() - phaseStart, rawOutputChars: totalRawChars, trimmedOutputChars: totalTrimmedChars });
      return { status: 'circuit-breaker', slug: plan.slug, phase: phase.id, reason: `Verification failed after ${maxRetries + 1} attempts:\n${feedback}`, workDir };
    }

    const shouldCritique = critic !== 'none' && (criticMode === 'each' || (criticMode === 'critical' && Boolean(phase.critical)));
    if (shouldCritique) {
      let criticPassed = false;
      for (let pass = 0; pass <= maxCriticFixes; pass += 1) {
        git(workDir, ['add', '-A']);
        const diffText = git(workDir, ['diff', '--cached']).stdout || '';
        const cr = invokeAdapter({ adapter: critic, role: 'critic', prompt: buildCriticPrompt(plan, phase, workDir, diffText), workDir, phase, attempt: pass + 1, mockHandler: hooks.mockHandler });
        const verdict = parseCriticVerdict(cr.output);
        criticVerdict = verdict.verdict;
        if (verdict.verdict === 'PASS') {
          criticPassed = true;
          break;
        }
        if (pass >= maxCriticFixes) break;
        const fixFeedback = `Critic FAIL:\n${JSON.stringify(verdict.blockingIssues, null, 2)}`;
        invokeAdapter({ adapter: generator, role: 'generator', prompt: buildGeneratorPrompt(plan, phase, workDir, fixFeedback), workDir, phase, attempt: pass + 2, mockHandler: hooks.mockHandler });
        const reGate = runVerificationGate();
        if (!reGate.ok) {
          return { status: 'circuit-breaker', slug: plan.slug, phase: phase.id, reason: `Re-verification after Critic fix failed:\n${reGate.error}`, workDir };
        }
      }
      if (!criticPassed) {
        appendMetric(workDir, { event: 'critic_failed', slug: plan.slug, phase: phase.id, criticVerdict: 'FAIL', durationMs: Date.now() - phaseStart });
        return { status: 'critic-circuit-breaker', slug: plan.slug, phase: phase.id, reason: `Critic remained FAIL after ${maxCriticFixes} fix pass(es)`, workDir };
      }
    }

    phase.status = 'done';
    writeJsonAtomic(workPlanPath, plan);
    if (workPlanPath !== absPlanPath) writeJsonAtomic(absPlanPath, plan);
    updateHandoff(workDir, plan, phase, 'done');

    git(workDir, ['add', '-A']);
    if (hasStagedSecrets(workDir)) {
      git(workDir, ['reset']);
      return { status: 'security-blocked', slug: plan.slug, phase: phase.id, reason: 'Secret detected in staged diff before commit', workDir };
    }
    if (git(workDir, ['status', '--porcelain']).stdout.trim()) {
      const commit = git(workDir, ['-c', 'user.name=pingelo-run', '-c', 'user.email=pingelo@local', 'commit', '-m', `feat(${plan.slug}): complete ${phase.id}`]);
      if (commit.status !== 0) throw new Error(`git commit failed for ${phase.id}: ${commit.stderr || commit.stdout}`);
    }

    appendMetric(workDir, {
      event: 'phase_done',
      slug: plan.slug,
      phase: phase.id,
      criticVerdict,
      durationMs: Date.now() - phaseStart,
      rawOutputChars: totalRawChars,
      trimmedOutputChars: totalTrimmedChars,
    });
    completedPhases.push(phase.id);
  }

  if (critic !== 'none' && criticMode === 'end' && baseSha) {
    const diffText = git(workDir, ['diff', `${baseSha}..HEAD`]).stdout || '';
    const cr = invokeAdapter({
      adapter: critic,
      role: 'critic',
      prompt: buildCriticPrompt(plan, { id: 'consolidated', title: 'Consolidated Diff', goal: plan.slug }, workDir, diffText),
      workDir,
      phase: { id: 'consolidated' },
      attempt: 1,
      mockHandler: hooks.mockHandler,
    });
    if (parseCriticVerdict(cr.output).verdict !== 'PASS') {
      return { status: 'critic-circuit-breaker', slug: plan.slug, phase: 'consolidated', reason: 'End consolidated Critic returned FAIL', workDir };
    }
  }

  return { status: 'completed', slug: plan.slug, workDir, completedPhases };
}

function main() {
  const opts = parseCli(process.argv.slice(2));
  try {
    const result = runAutonomousPlan(opts);
    process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
    const ok = ['completed', 'already-done', 'dry-run'].includes(result.status) || result.cleaned === true;
    process.exit(ok ? 0 : 1);
  } catch (err) {
    process.stderr.write(`pingelo-run: ${err.message}\n`);
    process.exit(2);
  }
}

if (process.argv[1]?.endsWith('pingelo-run.mjs')) {
  main();
}
