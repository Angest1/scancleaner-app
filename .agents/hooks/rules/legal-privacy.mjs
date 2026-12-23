import { scanLines } from './helpers.mjs';

const THIRD_PARTY_CDN_RE =
  /https?:\/\/(?:fonts\.googleapis\.com|fonts\.gstatic\.com|use\.typekit\.net|kit\.fontawesome\.com|cdnjs\.cloudflare\.com|cdn\.jsdelivr\.net|unpkg\.com|cdn\.tailwindcss\.com|ajax\.googleapis\.com|maxcdn\.bootstrapcdn\.com|stackpath\.bootstrapcdn\.com|gravatar\.com)\b/i;

const REPLAY_RE =
  /\b(?:hotjar|fullstory|clarity\.ms|logrocket|smartlook|mouseflow|luckyorange|inspectlet|rrweb|replayIntegration|replaysSessionSampleRate|replaysOnErrorSampleRate|FS\.identify|datadogRum)\b/i;

export const rules = [
  {
    id: 'leg-no-third-party-font-cdn',
    domain: 'legal-privacy',
    severity: 'error',
    source: '.agents/skills/third-party-privacy/SKILL.md',
    check(ctx) {
      return scanLines(ctx, THIRD_PARTY_CDN_RE, {
        id: 'leg-no-third-party-font-cdn',
        severity: 'error',
        source: '.agents/skills/third-party-privacy/SKILL.md',
        message: 'External font/CDN host leaks visitor IPs at runtime.',
        fix: 'Self-host fonts/assets locally or use a build-time bundler serving from your own domain.',
      });
    },
  },
  {
    id: 'leg-no-session-replay',
    domain: 'legal-privacy',
    severity: 'error',
    source: '.agents/skills/tracking-consent/SKILL.md',
    check(ctx) {
      return scanLines(ctx, REPLAY_RE, {
        id: 'leg-no-session-replay',
        severity: 'error',
        source: '.agents/skills/tracking-consent/SKILL.md',
        message: 'Session replay, heatmap, or keystroke capture SDK detected.',
        fix: 'Remove session replay SDKs (or gate behind explicit opt-in consent with full input masking and DPA).',
      });
    },
  },
  {
    id: 'leg-no-error-tracker-pii',
    domain: 'legal-privacy',
    severity: 'error',
    source: '.agents/skills/tracking-consent/SKILL.md',
    check(ctx) {
      return scanLines(ctx, /\bsendDefaultPii\s*:\s*true\b/, {
        id: 'leg-no-error-tracker-pii',
        severity: 'error',
        source: '.agents/skills/tracking-consent/SKILL.md',
        message: 'Error tracker configured with sendDefaultPii: true.',
        fix: 'Set sendDefaultPii: false and redact PII inside beforeSend.',
      });
    },
  },
  {
    id: 'leg-youtube-nocookie-embed',
    domain: 'legal-privacy',
    severity: 'warn',
    source: '.agents/skills/third-party-privacy/SKILL.md',
    check(ctx) {
      return scanLines(ctx, /https?:\/\/(?:www\.)?youtube\.com\/embed\//i, {
        id: 'leg-youtube-nocookie-embed',
        severity: 'warn',
        source: '.agents/skills/third-party-privacy/SKILL.md',
        message: 'Standard youtube.com/embed sets tracking cookies before user interaction.',
        fix: 'Use a click-to-load facade with https://www.youtube-nocookie.com/embed/.',
      });
    },
  },
  {
    id: 'leg-no-prechecked-consent',
    domain: 'legal-privacy',
    severity: 'error',
    source: '.agents/skills/tracking-consent/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /<input\b[^>]*type\s*=\s*["']checkbox["'][^>]*\b(?:checked|defaultChecked)\b[^>]*>/i,
        {
          id: 'leg-no-prechecked-consent',
          severity: 'error',
          source: '.agents/skills/tracking-consent/SKILL.md',
          message: 'Pre-checked consent/marketing/terms checkbox violates affirmative consent rules.',
          fix: 'Remove defaultChecked/checked so the user opts in affirmatively.',
        },
        { filter: (line) => /(?:consent|marketing|newsletter|terms|privacy|cookies|subscribe|promo)/i.test(line) },
      );
    },
  },
  {
    id: 'leg-consent-gated-pixel',
    domain: 'legal-privacy',
    severity: 'warn',
    source: '.agents/skills/tracking-consent/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /<script\b[^>]*src\s*=\s*["'][^"']*(?:connect\.facebook\.net|fbevents\.js|analytics\.tiktok\.com|snap\.licdn\.com)/i,
        {
          id: 'leg-consent-gated-pixel',
          severity: 'warn',
          source: '.agents/skills/tracking-consent/SKILL.md',
          message: 'Third-party marketing pixel loaded statically via <script> tag before consent.',
          fix: 'Load marketing pixels dynamically only after explicit user consent is granted.',
        },
      );
    },
  },
];
