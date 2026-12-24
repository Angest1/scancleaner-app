import { isTestFile, scanLines } from './helpers.mjs';

// `).rejects.x()` or `.rejects.x()` on its own line continues a statement: its `await` is on the opening line.
function statementOpener(lines, index) {
  const indentOf = (line) => line.length - line.trimStart().length;
  if (!/^\s*[)\]}.]/.test(lines[index])) return '';
  const indent = indentOf(lines[index]);
  for (let i = index - 1; i >= 0; i -= 1) {
    if (!lines[i].trim() || indentOf(lines[i]) > indent || /^\s*[)\]}.]/.test(lines[i])) continue;
    return ` ${lines[i]}`;
  }
  return '';
}

export const rules = [
  {
    id: 'tst-no-focused-tests',
    domain: 'testing',
    severity: 'error',
    source: '.agents/skills/test-integrity/SKILL.md',
    check(ctx) {
      if (!isTestFile(ctx.relPath)) return [];
      return scanLines(ctx, /\b(?:it|test|describe)\.only\s*\(|\b(?:fit|fdescribe)\s*\(/, {
        id: 'tst-no-focused-tests',
        severity: 'error',
        source: '.agents/skills/test-integrity/SKILL.md',
        message: 'Focused test (.only/fit/fdescribe) silently skips the rest of the suite.',
        fix: 'Remove .only / fit / fdescribe so all tests execute.',
      });
    },
  },
  {
    id: 'tst-no-skipped-tests',
    domain: 'testing',
    severity: 'warn',
    source: '.agents/skills/test-integrity/SKILL.md',
    check(ctx) {
      if (!isTestFile(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\b(?:it|test|describe)\.skip\s*\(|\b(?:xit|xtest|xdescribe)\s*\(|@Ignore\b|@Disabled\b|pytest\.mark\.skip\b/,
        {
          id: 'tst-no-skipped-tests',
          severity: 'warn',
          source: '.agents/skills/test-integrity/SKILL.md',
          message: 'Skipped or disabled test detected.',
          fix: 'Fix and re-enable the test, or document an owner + expiry with agent-lint-ignore.',
        },
      );
    },
  },
  {
    id: 'tst-no-tautological-assert',
    domain: 'testing',
    severity: 'error',
    source: '.agents/skills/test-integrity/SKILL.md',
    check(ctx) {
      if (!isTestFile(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /expect\(\s*(true|false|null|\d+|'[^']*'|"[^"]*"|[A-Za-z_][A-Za-z0-9_.]*)\s*\)\.(?:toBe|toEqual|toStrictEqual)\(\s*\1\s*\)|expect\(\s*true\s*\)\.toBeTruthy\(\)|^\s*assert\s+(?:True|1\s*==\s*1)\s*$/,
        {
          id: 'tst-no-tautological-assert',
          severity: 'error',
          source: '.agents/skills/test-integrity/SKILL.md',
          message: 'Tautological assertion always passes and verifies nothing.',
          fix: 'Assert against real system output computed by the code under test.',
        },
      );
    },
  },
  {
    id: 'tst-await-promise-assert',
    domain: 'testing',
    severity: 'error',
    source: '.agents/skills/test-integrity/SKILL.md',
    check(ctx) {
      if (!isTestFile(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\.(?:resolves|rejects)\./,
        {
          id: 'tst-await-promise-assert',
          severity: 'error',
          source: '.agents/skills/test-integrity/SKILL.md',
          message: 'Promise assertion (.resolves/.rejects) is neither awaited nor returned.',
          fix: 'Prefix the assertion with await or return it from the test.',
        },
        { filter: (line, i, { lines }) => !/\b(?:await|return)\b/.test(line + statementOpener(lines, i)) },
      );
    },
  },
  {
    id: 'tst-no-swallowed-catch',
    domain: 'testing',
    severity: 'warn',
    source: '.agents/skills/test-integrity/SKILL.md',
    check(ctx) {
      if (!isTestFile(ctx.relPath)) return [];
      return scanLines(ctx, /catch\s*(?:\([^)]*\))?\s*\{\s*\}|except[^:]*:\s*pass\s*$/, {
        id: 'tst-no-swallowed-catch',
        severity: 'warn',
        source: '.agents/skills/test-integrity/SKILL.md',
        message: 'Empty catch/except block in test can swallow real failures.',
        fix: 'Assert the expected error explicitly (assert.rejects / expect(...).rejects.toThrow).',
      });
    },
  },
  {
    id: 'tst-no-fixed-sleep',
    domain: 'testing',
    severity: 'warn',
    source: '.agents/skills/test-evidence/SKILL.md',
    check(ctx) {
      if (!isTestFile(ctx.relPath)) return [];
      return scanLines(ctx, /\b(?:setTimeout|Thread\.sleep|time\.sleep|usleep)\s*\(/, {
        id: 'tst-no-fixed-sleep',
        severity: 'warn',
        source: '.agents/skills/test-evidence/SKILL.md',
        message: 'Fixed sleep in test causes flakiness and slow runs.',
        fix: 'Use fake timers, injected clocks, or deterministic event/condition waits.',
      });
    },
  },
  {
    id: 'tst-no-test-branch-in-prod',
    domain: 'testing',
    severity: 'error',
    source: '.agents/skills/test-integrity/SKILL.md',
    check(ctx) {
      if (isTestFile(ctx.relPath)) return [];
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /NODE_ENV\s*={2,3}\s*['"]test['"]|\bJEST_WORKER_ID\b|\bPYTEST_CURRENT_TEST\b|APP_ENV\s*={2,3}\s*['"]testing['"]/,
        {
          id: 'tst-no-test-branch-in-prod',
          severity: 'error',
          source: '.agents/skills/test-integrity/SKILL.md',
          message: 'Production code branches behavior on test-runner environment markers.',
          fix: 'Inject test doubles through interfaces/configuration instead of test-aware branches.',
        },
      );
    },
  },
];
