// Generator/Critic adapter invocation, mock runner, prompt builders, and JSON verdict parser for pingelo-run.mjs.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { redactSecrets } from './exec-trimmer.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const STDIN_PROMPT_THRESHOLD = 6000;

function readSafe(file) {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return '';
  }
}

function resolveBin(candidates) {
  for (const c of candidates) {
    const check = spawnSync(process.platform === 'win32' ? 'where' : 'which', [c], { encoding: 'utf8', windowsHide: true });
    if (check.status === 0 && check.stdout.trim()) return check.stdout.trim().split(/\r?\n/)[0];
  }
  return candidates[0];
}

/** Deterministic offline mock adapter supporting scripted scenarios via PINGELO_MOCK_SCENARIO env var. */
export function runBuiltInMock({ role, workDir, phase, attempt }) {
  const scenario = process.env.PINGELO_MOCK_SCENARIO || 'pass';
  if (role === 'generator') {
    if (scenario === 'blocked') {
      fs.writeFileSync(path.join(workDir, 'BLOCKED.md'), '# Blocked\nSpec contradiction in mock scenario.\n', 'utf8');
      return { ok: true, output: 'Wrote BLOCKED.md' };
    }
    const targetRel = (phase.expectedPaths && phase.expectedPaths[0]) || `src/${phase.id}.txt`;
    const targetAbs = path.join(workDir, targetRel);
    fs.mkdirSync(path.dirname(targetAbs), { recursive: true });
    if (scenario === 'critic-fail-then-pass' && attempt === 1) {
      fs.writeFileSync(targetAbs, `// phase ${phase.id} attempt 1 (needs fix)\nexport const ${phase.id.replace(/[^a-zA-Z0-9]/g, '_')} = 'UNSAFE';\n`, 'utf8');
    } else {
      fs.writeFileSync(targetAbs, `// phase ${phase.id} attempt ${attempt}\nexport const ${phase.id.replace(/[^a-zA-Z0-9]/g, '_')} = 'OK';\n`, 'utf8');
    }
    return { ok: true, output: `Mock generator wrote ${targetRel}` };
  }
  if (scenario === 'critic-always-fail') {
    return {
      ok: true,
      output: JSON.stringify({
        verdict: 'FAIL',
        blockingIssues: [{ severity: 'high', file: phase.expectedPaths?.[0] || 'src/index.ts', line: 1, rule: 'spec', message: 'Persistent defect in mock' }],
      }),
    };
  }
  if (scenario === 'critic-fail-then-pass') {
    const targetRel = (phase.expectedPaths && phase.expectedPaths[0]) || `src/${phase.id}.txt`;
    const content = readSafe(path.join(workDir, targetRel));
    if (content.includes('UNSAFE')) {
      return {
        ok: true,
        output: JSON.stringify({
          verdict: 'FAIL',
          blockingIssues: [{ severity: 'high', file: targetRel, line: 2, rule: 'authz', message: 'Replace UNSAFE marker with safe implementation' }],
        }),
      };
    }
  }
  return { ok: true, output: JSON.stringify({ verdict: 'PASS', blockingIssues: [] }) };
}

/** Invokes the configured Generator or Critic adapter cleanly (stdin/temp file for >6000 chars on Windows). */
export function invokeAdapter({ adapter, role, prompt, workDir, phase, attempt, mockHandler }) {
  if (adapter === 'none') {
    return { ok: true, output: JSON.stringify({ verdict: 'PASS', blockingIssues: [] }) };
  }
  if (adapter === 'mock') {
    if (typeof mockHandler === 'function') {
      return mockHandler({ role, prompt, workDir, phase, attempt });
    }
    return runBuiltInMock({ role, workDir, phase, attempt });
  }

  let cmd;
  let args;
  let useStdin = prompt.length > STDIN_PROMPT_THRESHOLD;
  let tmpFile = null;

  if (adapter === 'agy') {
    cmd = resolveBin(process.platform === 'win32' ? ['agy.exe', 'agy.cmd', 'agy'] : ['agy']);
    args = useStdin ? ['-p', '-'] : ['-p', prompt];
  } else if (adapter === 'claude') {
    cmd = resolveBin(process.platform === 'win32' ? ['claude.exe', 'claude.cmd', 'claude'] : ['claude']);
    args = useStdin ? ['-p', '--output-format', 'text'] : ['-p', prompt, '--output-format', 'text'];
  } else if (adapter === 'codex') {
    cmd = resolveBin(process.platform === 'win32' ? ['codex.exe', 'codex.cmd', 'codex'] : ['codex']);
    args = useStdin ? ['exec', '-'] : ['exec', prompt];
  } else if (adapter === 'custom') {
    const custom = process.env.PINGELO_RUNNER_CMD || '';
    if (!custom) throw new Error('PINGELO_RUNNER_CMD must be set when using --generator custom or --critic custom');
    const parts = custom.match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g)?.map((s) => s.replace(/^['"]|['"]$/g, '')) || [];
    cmd = parts[0];
    args = parts.slice(1);
    useStdin = true;
  } else {
    throw new Error(`Unknown adapter: ${adapter}`);
  }

  if (useStdin && adapter === 'agy') {
    tmpFile = path.join(os.tmpdir(), `pingelo-prompt-${process.pid}-${Date.now()}.txt`);
    fs.writeFileSync(tmpFile, prompt, 'utf8');
  }

  try {
    const res = spawnSync(cmd, args, {
      cwd: workDir,
      input: useStdin ? prompt : undefined,
      env: {
        ...process.env,
        PINGELO_EXECUTION_MODE: 'factory',
        PINGELO_ROLE: role,
        ...(tmpFile ? { PINGELO_PROMPT_FILE: tmpFile } : {}),
      },
      encoding: 'utf8',
      windowsHide: true,
      maxBuffer: 8 * 1024 * 1024,
    });
    return { ok: res.status === 0, output: `${res.stdout || ''}${res.stderr || ''}`.trim() };
  } finally {
    if (tmpFile) fs.rmSync(tmpFile, { force: true });
  }
}

export function parseCriticVerdict(raw) {
  const text = String(raw || '').trim();
  const match = text.match(/\{[\s\S]*\}/);
  if (!match) {
    return { verdict: 'FAIL', blockingIssues: [{ severity: 'high', file: 'unknown', line: 1, rule: 'spec', message: 'Critic did not return valid JSON' }] };
  }
  try {
    const parsed = JSON.parse(match[0]);
    const issues = Array.isArray(parsed.blockingIssues) ? parsed.blockingIssues : [];
    const hasBlocking = issues.some((i) => i && (i.severity === 'critical' || i.severity === 'high'));
    const verdict = parsed.verdict === 'FAIL' || hasBlocking ? 'FAIL' : 'PASS';
    return { verdict, blockingIssues: issues };
  } catch {
    return { verdict: 'FAIL', blockingIssues: [{ severity: 'high', file: 'unknown', line: 1, rule: 'spec', message: 'Unparseable Critic JSON output' }] };
  }
}

export function buildGeneratorPrompt(plan, phase, workDir, retryFeedback = '') {
  const spec = plan.specPath ? readSafe(path.join(workDir, plan.specPath)).slice(0, 6000) : '';
  const adrs = (plan.adrPaths || []).map((p) => `### ${p}\n${readSafe(path.join(workDir, p)).slice(0, 2000)}`).join('\n\n');
  return [
    `Execute ONLY phase "${phase.id}" (${phase.title || ''}) of plan "${plan.slug}".`,
    `Goal: ${phase.goal || ''}`,
    `Expected paths: ${(phase.expectedPaths || []).join(', ') || 'as specified'}`,
    `Allowed dependencies: ${(plan.allowedDependencies || []).join(', ') || 'none'}`,
    'If there is an unresolvable specification contradiction, write BLOCKED.md and stop.',
    spec ? `\n## Spec (${plan.specPath})\n${spec}` : '',
    adrs ? `\n## ADRs\n${adrs}` : '',
    retryFeedback ? `\n## Previous Verification / Critic Feedback\n${redactSecrets(retryFeedback)}` : '',
  ].filter(Boolean).join('\n');
}

export function buildCriticPrompt(plan, phase, workDir, diffText) {
  const spec = plan.specPath ? readSafe(path.join(workDir, plan.specPath)).slice(0, 5000) : '';
  const adrs = (plan.adrPaths || []).map((p) => `### ${p}\n${readSafe(path.join(workDir, p)).slice(0, 2000)}`).join('\n\n');
  const criticSkill = readSafe(path.join(workDir, '.agents', 'skills', 'code-critic', 'SKILL.md'))
    || readSafe(path.resolve(HERE, '..', '..', '.agents', 'skills', 'code-critic', 'SKILL.md'));
  return [
    criticSkill,
    `\n## Target Phase: ${phase.id} — ${phase.title || ''}\nGoal: ${phase.goal || ''}`,
    spec ? `\n## Spec (${plan.specPath})\n${spec}` : '',
    adrs ? `\n## ADRs\n${adrs}` : '',
    `\n## Git Diff\n\`\`\`diff\n${redactSecrets(diffText).slice(0, 12000)}\n\`\`\``,
    '\nReturn ONLY valid JSON: { "verdict": "PASS" | "FAIL", "blockingIssues": [...] }',
  ].filter(Boolean).join('\n');
}
