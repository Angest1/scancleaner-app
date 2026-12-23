import { scanLines } from './helpers.mjs';

const UI_FILE_RE = /\.(?:tsx|jsx|vue|svelte|astro|html|css|scss|sass|less)$|\.blade\.php$/;
const STYLE_FILE_RE = /\.(?:css|scss|sass|less)$/;

export const rules = [
  {
    id: 'motion-compositor-only',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\btransition(?:-property)?\s*:\s*[^;]*\b(?:width|height|top|left|right|bottom|margin|padding|box-shadow)\b/i,
        {
          id: 'motion-compositor-only',
          severity: 'error',
          source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
          message: 'Transition animates layout-thrashing property instead of compositor properties.',
          fix: 'Animate only transform and opacity to stay within the 60fps compositor budget.',
        },
      );
    },
  },
  {
    id: 'motion-no-transition-all',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/animation-performance/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\btransition\s*:\s*all\b|\btransition-all\b/i,
        {
          id: 'motion-no-transition-all',
          severity: 'error',
          source: '.agents/skills/animation-performance/SKILL.md',
          message: 'Avoid transition: all / transition-all; it animates unintended layout properties.',
          fix: 'Explicitly transition transform, opacity, or colors (e.g., transition-transform / transition-opacity).',
        },
      );
    },
  },
  {
    id: 'motion-popover-no-scale-zero',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /(?:popover|modal|menu|tooltip|dropdown)[^\r\n]*(?:scale\(\s*0\s*\)|\bscale-0\b)|(?:scale\(\s*0\s*\)|\bscale-0\b)[^\r\n]*(?:popover|modal|menu|tooltip|dropdown)/i,
        {
          id: 'motion-popover-no-scale-zero',
          severity: 'error',
          source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
          message: 'Popover/modal/menu scales from 0 instead of 0.95.',
          fix: 'Start entrance from scale(0.95) + opacity: 0 anchored to the trigger origin.',
        },
      );
    },
  },
  {
    id: 'motion-no-bounce-everyday-ui',
    domain: 'ui-ux',
    severity: 'warn',
    source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
    check(ctx) {
      if (!UI_FILE_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\banimate-bounce\b|\bbounce\s*:\s*0?\.[1-9]/i,
        {
          id: 'motion-no-bounce-everyday-ui',
          severity: 'warn',
          source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
          message: 'Playful bounce animation detected on UI control.',
          fix: 'Use critical damping or clean ease-out/ease-in-out timing for everyday controls.',
        },
      );
    },
  },
  {
    id: 'motion-reduced-motion-required',
    domain: 'ui-ux',
    severity: 'error',
    source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
    check(ctx) {
      if (!STYLE_FILE_RE.test(ctx.relPath)) return [];
      if (!/@keyframes\b|\banimation(?:-name)?\s*:/i.test(ctx.content)) return [];
      if (/prefers-reduced-motion\s*:\s*reduce/i.test(ctx.content)) return [];
      return [
        {
          ruleId: 'motion-reduced-motion-required',
          line: 1,
          severity: 'error',
          source: '.agents/skills/ui-motion-ergonomics/SKILL.md',
          message: 'Stylesheet defines @keyframes/animation without @media (prefers-reduced-motion: reduce).',
          fix: 'Add a @media (prefers-reduced-motion: reduce) block collapsing spatial motion.',
        },
      ];
    },
  },
];
