import { scanLines } from './helpers.mjs';

const UI_FILE_RE = /\.(?:tsx|jsx|vue|svelte|astro|html|css|scss|sass|less)$|\.blade\.php$/;
const MARKUP_RE = /\.(?:tsx|jsx|vue|svelte|astro|html)$|\.blade\.php$/;

export const rules = [
  {
    id: 'ui-slop-instrument-serif',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /Instrument\s+Serif/i,
        {
          id: 'ui-slop-instrument-serif',
          severity: 'error',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'Cliché Instrument Serif font detected (banned AI Design Slop pattern).',
          fix: 'Use the project typography scale from DESIGN.md or declare an explicit exception.',
        },
      );
    },
  },
  {
    id: 'ui-slop-fake-terminal-breadcrumb',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        />\s*\/\/\s*0?\d+\s*\/[^<]+</,
        {
          id: 'ui-slop-fake-terminal-breadcrumb',
          severity: 'error',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'Fake code/terminal breadcrumb ("// 01 / ...") detected in UI markup.',
          fix: 'Use plain navigation breadcrumbs or clean section headings.',
        },
      );
    },
  },
  {
    id: 'ui-slop-decorative-section-numbers',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<(?:h[2-4]|span)\b[^>]*>\s*0[1-9]\.\s+[A-Za-z]/,
        {
          id: 'ui-slop-decorative-section-numbers',
          severity: 'warn',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'Decorative section numbering ("01. ...") detected on heading/label.',
          fix: 'Remove decorative numbers unless the sequence is functionally ordered.',
        },
      );
    },
  },
  {
    id: 'ui-slop-uppercase-wide-tracking',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\buppercase\b[^\r\n"']*\btracking-(?:widest|wider|\[0\.[2-9]em\])|\btracking-(?:widest|wider)\b[^\r\n"']*\buppercase\b/,
        {
          id: 'ui-slop-uppercase-wide-tracking',
          severity: 'warn',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'ALL CAPS label with wide tracking detected (AI template cliché).',
          fix: 'Use sentence-case labels with clean typographic hierarchy.',
        },
      );
    },
  },
  {
    id: 'ui-slop-generic-gradient-neon',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\bbg-gradient-to-(?:r|br|tr)\b[^\r\n"']*(?:purple|violet|fuchsia|pink|cyan)|\bshadow-\[0_0_(?:20|30|40)px_/,
        {
          id: 'ui-slop-generic-gradient-neon',
          severity: 'warn',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'Generic neon/purple gradient or glow shadow detected.',
          fix: 'Replace with clean solid or art-directed surfaces defined in DESIGN.md.',
        },
      );
    },
  },
  {
    id: 'ui-slop-hr-overuse',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      const matches = ctx.content.match(/<hr\b/gi);
      if (!matches || matches.length < 4) return [];
      return [
        {
          ruleId: 'ui-slop-hr-overuse',
          line: 1,
          severity: 'warn',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: `Found ${matches.length} <hr> dividers in one file (overuse of horizontal rules).`,
          fix: 'Replace repetitive dividers with consistent spacing and subtle surface contrast.',
        },
      ];
    },
  },
  {
    id: 'ui-slop-heading-trailing-period',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<h[12]\b[^>]*>[^<{]+\.<\/h[12]>/i,
        {
          id: 'ui-slop-heading-trailing-period',
          severity: 'warn',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'Unnecessary trailing period in <h1>/<h2> headline.',
          fix: 'Remove the trailing period from display headings and card titles.',
        },
      );
    },
  },
  {
    id: 'ui-slop-heading-italic',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<h[12]\b[^>]*class(?:Name)?=["'][^"']*\bitalic\b[^"']*["']|<h[12]\b[^>]*>.*<em>.*<\/em>.*<\/h[12]>/i,
        {
          id: 'ui-slop-heading-italic',
          severity: 'warn',
          source: '.agents/skills/ui-anti-slop-audit/SKILL.md',
          message: 'Italicized headline detected (faux editorial cliché).',
          fix: 'Use weight, scale, or contrast instead of italic emphasis in display headlines.',
        },
      );
    },
  },
];
