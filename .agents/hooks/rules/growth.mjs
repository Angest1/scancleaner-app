import { scanLines } from './helpers.mjs';

const LAYOUT_RE = /(?:layout|head|_document|index\.html|app\.blade)/i;
const NONCONTENT_RE = /(?:^|\/)(?:404|not-found|error|login|signin|sign-in|register|signup|sign-up|dashboard|admin|checkout|thank|gracias)[^/]*$/i;

export const rules = [
  {
    id: 'grw-no-legacy-ua',
    domain: 'growth',
    severity: 'error',
    source: '.agents/skills/google-analytics/SKILL.md',
    check(ctx) {
      return scanLines(ctx, /\bUA-\d{4,10}-\d{1,2}\b|google-analytics\.com\/analytics\.js|\bga\(\s*['"]create['"]/, {
        id: 'grw-no-legacy-ua',
        severity: 'error',
        source: '.agents/skills/google-analytics/SKILL.md',
        message: 'Legacy Universal Analytics (UA- / analytics.js) detected.',
        fix: 'Remove deprecated Universal Analytics code and migrate to GA4 with Consent Mode v2.',
      });
    },
  },
  {
    id: 'grw-no-pii-in-analytics',
    domain: 'growth',
    severity: 'error',
    source: '.agents/skills/google-analytics/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /(?:gtag\(\s*['"]event['"]|dataLayer\.push\(|user_id\s*[:=])[^\r\n]*(?:\bemail\b|\be-mail\b|\bphone\b|\btelefono\b|\brut\b|\bdni\b|\bfull_?name\b)/i,
        {
          id: 'grw-no-pii-in-analytics',
          severity: 'error',
          source: '.agents/skills/google-analytics/SKILL.md',
          message: 'Possible PII (email, phone, national ID, full name) sent to analytics payload.',
          fix: 'Strip PII from analytics events and use opaque pseudonymous identifiers.',
        },
      );
    },
  },
  {
    id: 'grw-robots-no-disallow-all',
    domain: 'growth',
    severity: 'error',
    source: '.agents/skills/seo-search-console/SKILL.md',
    check(ctx) {
      if (!/(?:^|\/)robots\.txt$/i.test(ctx.relPath)) return [];
      let inAllOrAdsense = false;
      for (let i = 0; i < ctx.lines.length; i += 1) {
        const line = ctx.lines[i].trim();
        if (/^User-agent\s*:\s*(?:\*|Mediapartners-Google)$/i.test(line)) {
          inAllOrAdsense = true;
        } else if (/^User-agent\s*:/i.test(line)) {
          inAllOrAdsense = false;
        } else if (inAllOrAdsense && /^Disallow\s*:\s*\/\s*$/i.test(line)) {
          return [
            {
              ruleId: 'grw-robots-no-disallow-all',
              line: i + 1,
              severity: 'error',
              source: '.agents/skills/seo-search-console/SKILL.md',
              message: 'robots.txt blocks crawling globally (Disallow: /) for all agents or Mediapartners-Google.',
              fix: 'Allow public pages and restrict only private/admin routes (protect staging via auth/X-Robots-Tag).',
            },
          ];
        }
      }
      return [];
    },
  },
  {
    id: 'grw-no-layout-noindex',
    domain: 'growth',
    severity: 'error',
    source: '.agents/skills/seo-search-console/SKILL.md',
    check(ctx) {
      if (!LAYOUT_RE.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /<meta\b[^>]*name\s*=\s*["']robots["'][^>]*noindex/i,
        {
          id: 'grw-no-layout-noindex',
          severity: 'error',
          source: '.agents/skills/seo-search-console/SKILL.md',
          message: 'Hardcoded noindex meta tag in shared layout or base HTML template.',
          fix: 'Gate noindex by environment/route so public production pages remain indexable.',
        },
      );
    },
  },
  {
    id: 'grw-adsense-no-noncontent-page',
    domain: 'growth',
    severity: 'error',
    source: '.agents/skills/google-adsense/SKILL.md',
    check(ctx) {
      if (!NONCONTENT_RE.test(ctx.relPath)) return [];
      return scanLines(ctx, /\badsbygoogle\b|pagead2\.googlesyndication\.com|google_ad_client/, {
        id: 'grw-adsense-no-noncontent-page',
        severity: 'error',
        source: '.agents/skills/google-adsense/SKILL.md',
        message: 'AdSense code placed on a non-content page (login, admin, 404, checkout).',
        fix: 'Remove ad units from non-content utility, auth, error, and checkout screens.',
      });
    },
  },
];
