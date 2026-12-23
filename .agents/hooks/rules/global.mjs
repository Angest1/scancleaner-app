import { isTestFile, scanLines } from './helpers.mjs';

export const rules = [
  {
    id: 'arch-max-file-lines',
    domain: 'global',
    severity: 'warn',
    source: '.agents/skills/architecture/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb|java|kt|rs|cs|vue|svelte|astro|css|scss)$/.test(ctx.relPath)) {
        return [];
      }
      if (isTestFile(ctx.relPath)) return [];
      if (ctx.lines.length > 400) {
        return [
          {
            ruleId: 'arch-max-file-lines',
            line: 401,
            severity: 'warn',
            source: '.agents/skills/architecture/SKILL.md',
            message: `File has ${ctx.lines.length} lines (max recommended: 400 for SRP modularity).`,
            fix: 'Split cohesive responsibilities into smaller focused modules.',
          },
        ];
      }
      return [];
    },
  },
  {
    id: 'code-no-debugger',
    domain: 'global',
    severity: 'error',
    source: 'AGENTS.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|vue|svelte|astro)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\bdebugger\s*;?/,
        {
          id: 'code-no-debugger',
          severity: 'error',
          source: 'AGENTS.md',
          message: 'Leftover debugger statement found in source code.',
          fix: 'Remove the debugger statement before committing or finishing.',
        },
      );
    },
  },
  {
    id: 'code-no-merge-conflict-markers',
    domain: 'global',
    severity: 'error',
    source: '.agents/skills/git-workflow/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /^(?:<{7}\s|={7}$|>{7}\s)/,
        {
          id: 'code-no-merge-conflict-markers',
          severity: 'error',
          source: '.agents/skills/git-workflow/SKILL.md',
          message: 'Unresolved Git merge conflict marker detected.',
          fix: 'Resolve the merge conflict completely and remove all conflict markers.',
        },
        { skipComments: false, once: true },
      );
    },
  },
  {
    id: 'code-no-console-debug-leftover',
    domain: 'global',
    severity: 'warn',
    source: 'AGENTS.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|vue|svelte|astro)$/.test(ctx.relPath)) return [];
      if (isTestFile(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\bconsole\.(?:debug|trace)\s*\(/,
        {
          id: 'code-no-console-debug-leftover',
          severity: 'warn',
          source: 'AGENTS.md',
          message: 'Temporary console.debug/console.trace statement left in source.',
          fix: 'Remove debug logging or route through the structured logger.',
        },
      );
    },
  },
  {
    id: 'odd-feature-spec-structure',
    domain: 'global',
    severity: 'error',
    source: '.agents/skills/adaptive-workflow/SKILL.md',
    check(ctx) {
      const isFeatureSpec =
        /(?:^|\/)feature-spec[^/]*\.md$/i.test(ctx.relPath) ||
        /^\.agents\/specs\/feature-[^/]*\.md$/i.test(ctx.relPath);
      if (!isFeatureSpec) return [];

      const findings = [];
      const verbatimIdx = ctx.lines.findIndex((l) => /^##\s+Verbatim Request\b/i.test(l.trim()));
      if (verbatimIdx === -1) {
        findings.push({
          ruleId: 'odd-feature-spec-structure',
          line: 1,
          severity: 'error',
          source: '.agents/skills/adaptive-workflow/SKILL.md',
          message: 'Tier 2 feature spec is missing required "## Verbatim Request" section.',
          fix: 'Add "## Verbatim Request" with the exact user request quoted in a Markdown blockquote (>).',
        });
      } else {
        let hasQuote = false;
        for (let i = verbatimIdx + 1; i < ctx.lines.length; i += 1) {
          const t = ctx.lines[i].trim();
          if (/^##\s+/.test(t)) break;
          if (/^>\s*\S/.test(t)) {
            hasQuote = true;
            break;
          }
        }
        if (!hasQuote) {
          findings.push({
            ruleId: 'odd-feature-spec-structure',
            line: verbatimIdx + 1,
            severity: 'error',
            source: '.agents/skills/adaptive-workflow/SKILL.md',
            message: '"## Verbatim Request" must contain at least one blockquote (>) quoting the user request verbatim.',
            fix: 'Quote the original user request verbatim using ">" inside "## Verbatim Request".',
          });
        }
      }

      const verifyIdx = ctx.lines.findIndex((l) => /^##\s+Acceptance\s*&\s*Verification Commands\b/i.test(l.trim()));
      if (verifyIdx === -1) {
        findings.push({
          ruleId: 'odd-feature-spec-structure',
          line: 1,
          severity: 'error',
          source: '.agents/skills/adaptive-workflow/SKILL.md',
          message: 'Tier 2 feature spec is missing required "## Acceptance & Verification Commands" section.',
          fix: 'Add "## Acceptance & Verification Commands" with concrete executable verification checks.',
        });
      }

      return findings;
    },
  },
];
