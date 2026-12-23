---
name: growth-baseline
description: Router for the growth guardrails - web analytics, ad monetization and search visibility. Decides what to measure, monetize and index before any Google tag, ad script or SEO change is added, and links the consent, performance and indexability rules. Read before adding Google Analytics, Tag Manager, AdSense, sitemaps, robots rules or Search Console setup.
metadata:
  kind: guardrail
  role: router
  pack: growth
---

# Growth Baseline Guardrail

## Purpose & Scope

Analytics, ads and search visibility share the same failure pattern: a script or setting is added for a business reason and silently creates a privacy, policy or visibility problem (tracking before consent, an ad account suspended for policy, a staging site indexed, a private share link in a search result). This router fixes the decisions that must exist before the tools are added, and lists the guardrail skills that own the detail.

No guardrail can promise search ranking or ad revenue. These skills make the site eligible, measurable and compliant; content quality, links and traffic determine the rest.

## Applies When

Adding or changing Google Analytics, Google Tag Manager, AdSense, ad slots, sitemaps, robots rules, canonical or meta tags, structured data, Search Console, redirects or URL structure, or any marketing script.

## Controls

| ID | Rule | Sev |
|---|---|---|
| GRW-00.1 | `docs/compliance-profile.md` records the growth decisions: analytics tool or none, monetization or none, and which URL areas are public and indexable versus private | H |
| GRW-00.2 | Every Google tag, pixel or ad script loads only through the consent system (`tracking-consent`), is listed in `docs/third-parties.md` (`third-party-privacy`) and is allowed explicitly in the CSP (`web-hardening`) | H |
| GRW-00.3 | An indexability map lists URL patterns as public and indexable, public but noindex, or private; private areas (application, admin, share links, API, staging) are never indexable | C |
| GRW-00.4 | Performance budgets hold after scripts and ads are added: Core Web Vitals field data does not regress (`performance-review`) | M |
| GRW-00.5 | Google accounts for Analytics, AdSense, Search Console and Tag Manager sit under organization-owned identities with MFA and at least two owners; access is reviewed quarterly | M |
| GRW-00.6 | The default is measurement without profiling: first-party cookieless analytics unless a documented need requires Google's ecosystem | L |

Decision guide:

| Need | Approach | Skill |
|---|---|---|
| Understand traffic and conversions | Cookieless first-party analytics, or GA4 behind consent | `google-analytics` |
| Monetize website content | AdSense on content pages, with a Google-certified consent platform for EEA, UK and Switzerland visitors | `google-adsense` |
| Monetize a mobile app | Mobile ads SDK, not AdSense | `android-hardening`, `age-gate` |
| Be found in Google | Technical eligibility plus Search Console monitoring | `seo-search-console` |
| Be found and cited by AI assistants | Per-class AI bot policy, server-rendered citable content, one entity, verified bot logging | `ai-crawlers-geo` |
| Any of the above for minors or unknown ages | Age policy first | `age-gate` |

Skill index:

| Skill | Owns |
|---|---|
| `google-analytics` | GA4 and Tag Manager: Consent Mode, PII in URLs and events, retention, property hygiene |
| `google-adsense` | AdSense policy, ads.txt, consent platform, placements, invalid traffic, layout shift |
| `seo-search-console` | robots, sitemaps, canonicals, status codes, rendering, structured data, vitals, Search Console |
| `ai-crawlers-geo` | AI bot classes in robots, hard blocks, bot verification and logs, AI referrals, entity, llms.txt, security.txt, IndexNow |

## Detection

`bash .agents/audit/scan.sh analytics`, `bash .agents/audit/scan.sh adsense`, `bash .agents/audit/scan.sh seo` (add a URL for the live checks), then each skill's detection steps.

## Fix Recipes

Fix in this order: consent and privacy (`tracking-consent`, `google-analytics`), policy and eligibility (`google-adsense`, `seo-search-console`), then performance. Each skill carries stack recipes.

## Verification

Evidence per skill; plus a clean-browser run with consent rejected showing no Google requests, and a Search Console check showing the expected pages indexed and private pages absent.

## Anti-Patterns & Traps

- Pasting a tag manager snippet from a marketing agency without review.
- Treating the sitemap as a way to hide or show pages (it is only a hint).
- Measuring everything "just in case" and keeping it forever.
- Promising a ranking or revenue outcome.

## Remediation Prompt

`prompts/remediation/27-google-analytics.md`, `prompts/remediation/28-google-adsense.md` `prompts/remediation/29-seo-search-console.md` and `prompts/remediation/49-ai-crawlers-geo.md`
