import { scanLines } from './helpers.mjs';

const MARKUP_RE = /\.(?:tsx|jsx|vue|svelte|astro|html)$|\.blade\.php$/;

export const rules = [
  {
    id: 'ui-img-aspect-ratio',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<img\b[^>]*>/i,
        {
          id: 'ui-img-aspect-ratio',
          severity: 'error',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: '<img> missing explicit width/height or aspect-ratio class (causes CLS).',
          fix: 'Add explicit width and height attributes or an aspect-* utility class.',
        },
        {
          filter: (line) =>
            /<img\b/i.test(line) &&
            !(/\bwidth\s*=/.test(line) && /\bheight\s*=/.test(line)) &&
            !/\baspect-(?:\[|\w+)/.test(line) &&
            !/\bfill\b/.test(line),
        },
      );
    },
  },
  {
    id: 'ui-img-alt-required',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/accessibility-review/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<img\b[^>]*>/i,
        {
          id: 'ui-img-alt-required',
          severity: 'error',
          source: '.agents/skills/accessibility-review/SKILL.md',
          message: '<img> element is missing an alt attribute (WCAG 2.2 AA).',
          fix: 'Provide descriptive alt="..." or alt="" for decorative images.',
        },
        { filter: (line) => /<img\b/i.test(line) && !/\balt\s*=/.test(line) },
      );
    },
  },
  {
    id: 'ui-no-div-onclick',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<(?:div|span)\b[^>]*\bonClick\s*=/i,
        {
          id: 'ui-no-div-onclick',
          severity: 'error',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: 'Non-semantic <div>/<span> used with onClick breaks keyboard & Enter flows.',
          fix: 'Replace with a native <button type="button"> or <a href="...">.',
        },
        { filter: (line) => !/\brole\s*=\s*["']button["']/.test(line) || !/\bonKeyDown\s*=/.test(line) },
      );
    },
  },
  {
    id: 'ui-hit-area-44px',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<(?:button|a)\b[^>]*class(?:Name)?=["'][^"']*\b(?:w-[4-8]|h-[4-8]|size-[4-8])\b[^"']*["']/i,
        {
          id: 'ui-hit-area-44px',
          severity: 'warn',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: 'Interactive button/link sized below 44x44px hit-area floor (Fitts Law).',
          fix: 'Add min-w-[44px] min-h-[44px] or expand hit area via padding/pseudo-element.',
        },
        { filter: (line) => !/min-w-\[44px\]|min-h-\[44px\]|min-w-11|min-h-11|p-[3-9]/.test(line) },
      );
    },
  },
  {
    id: 'ui-form-submit-handler',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<form\b[^>]*>/i,
        {
          id: 'ui-form-submit-handler',
          severity: 'warn',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: '<form> lacks an onSubmit or action handler for native Enter submission.',
          fix: 'Bind onSubmit={handleSubmit} (or action=...) and disable submit while pending.',
        },
        { filter: (line) => /<form\b[^>]*>/i.test(line) && !/\b(?:onSubmit|@submit|on:submit|action)\s*=/.test(line) },
      );
    },
  },
  {
    id: 'ui-html-lang-required',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/accessibility-review/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<html\b[^>]*>/i,
        {
          id: 'ui-html-lang-required',
          severity: 'error',
          source: '.agents/skills/accessibility-review/SKILL.md',
          message: '<html> element is missing a lang attribute.',
          fix: 'Add lang="en" (or the page locale) to the <html> element.',
        },
        { filter: (line) => /<html\b[^>]*>/i.test(line) && !/\blang\s*=/.test(line) },
      );
    },
  },
  {
    id: 'ui-anchor-scroll-margin',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<(?:h[1-4]|section)\b[^>]*\bid\s*=\s*["'][^"']+["'][^>]*>/i,
        {
          id: 'ui-anchor-scroll-margin',
          severity: 'warn',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: 'Anchored heading/section with id lacks scroll-margin-top / scroll-mt-*.',
          fix: 'Add scroll-mt-20 (or CSS scroll-margin-top) so sticky headers do not cover it.',
        },
        { filter: (line) => !/scroll-mt-|scroll-margin-top/.test(line) },
      );
    },
  },
  {
    id: 'ui-validate-not-on-keydown',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!MARKUP_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\bonChange\s*=\s*\{[^}]*(?:setError|validateField)\s*\(/,
        {
          id: 'ui-validate-not-on-keydown',
          severity: 'warn',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: 'Eager validation triggered on every keystroke inside onChange.',
          fix: 'Validate on onBlur or onSubmit, and clear errors when the value becomes valid.',
        },
      );
    },
  },
  {
    id: 'ui-og-metadata-present',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-ux-core/SKILL.md',
    check(ctx) {
      if (!/(?:^|\/)index\.html$/i.test(ctx.relPath)) return [];
      if (!/<head\b/i.test(ctx.content)) return [];
      const hasOgTitle = /property\s*=\s*["']og:title["']/i.test(ctx.content);
      const hasOgImage = /property\s*=\s*["']og:image["']/i.test(ctx.content);
      if (hasOgTitle && hasOgImage) return [];
      return [
        {
          ruleId: 'ui-og-metadata-present',
          line: 1,
          severity: 'warn',
          source: '.agents/skills/ui-ux-core/SKILL.md',
          message: 'Public index.html is missing Open Graph metadata (og:title and/or og:image).',
          fix: 'Add <meta property="og:title">, <meta property="og:description">, and 1200x630 <meta property="og:image">.',
        },
      ];
    },
  },
];
