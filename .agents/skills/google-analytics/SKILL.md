---
name: google-analytics
description: Use Google Analytics 4 and Tag Manager without legal or data-quality problems - consent defaults and Consent Mode v2, no PII or secret tokens in URLs and events, retention and sharing settings, property hygiene, event plan and access control. Read before adding or changing GA4, gtag, Tag Manager containers, events or Google signals.
metadata:
  kind: guardrail
  pack: growth
---

# Google Analytics Guardrail

## Purpose & Scope

Analytics tags are the most common source of tracking claims and of accidental personal-data leaks (emails and secret tokens inside page URLs). Google's terms forbid sending personally identifiable information to Analytics, and EEA and UK ad features need Consent Mode v2 signals (`ad_user_data`, `ad_personalization`, required since March 2024). This skill keeps GA4 lawful, minimal and trustworthy. Consent mechanics live in `tracking-consent`; this skill covers what is specific to Google's tools.

## Applies When

GA4 (`gtag.js`), Google Tag Manager containers, Google signals, Google Ads linking, custom events, user IDs, Search Console or AdSense linking, server-side tagging.

## Controls

| ID | Rule | Sev |
|---|---|---|
| ANA-01.1 | Where consent is required, Google tags do not load (basic mode) or load only with all consent signals denied by default (advanced mode, only if counsel approves): `analytics_storage`, `ad_storage`, `ad_user_data`, `ad_personalization` | H |
| ANA-01.2 | Consent defaults are set before any Google tag runs and are updated on the user's choice; the choice persists and can be withdrawn | H |
| ANA-01.3 | No personal data in events, parameters, user properties, page titles or URLs: emails, names, phones, national ids, precise coordinates, free text | C |
| ANA-01.4 | Secret or personal URL parts (reset and invite tokens, share codes, session ids, email query parameters) are removed from the reported page location and referrer, and route ids are templated in paths | C |
| ANA-01.5 | Authenticated application screens are excluded from analytics or reported with templated paths and no account data unless a documented purpose exists | H |
| ANA-01.6 | `user_id`, if used, is a pseudonymous internal id, never an email, and only with consent; no cross-device linking for under-age or unknown-age users | H |
| ANA-01.7 | Data retention is set deliberately (default 2 months; 14 months is the maximum for standard properties) and recorded in the privacy documentation | M |
| ANA-01.8 | Google signals, ads personalization and data-sharing settings are off unless needed and consented; the data processing terms are accepted in the property | M |
| ANA-01.9 | One property per product and environment: development and staging do not send to production; internal traffic is defined and filtered; payment and auth domains are excluded as referrals; cross-domain is configured where needed | M |
| ANA-01.10 | `docs/analytics-plan.md` lists every event with name, parameters, purpose and owner; no sensitive categories (health, finance, precise location, minors) | M |
| ANA-01.11 | Only one collector is active (no duplicate `gtag.js` plus Tag Manager firing the same tag); legacy Universal Analytics code and IDs are gone | M |
| ANA-01.12 | Tag Manager governance: publish rights limited, changes reviewed, no custom HTML tags from unreviewed sources, container versions annotated | H |
| ANA-01.13 | Cookie policy lists the Google cookies; privacy policy names Google as a processor with the transfer basis and retention | H |
| ANA-01.14 | Access follows least privilege, uses organization accounts with MFA, and is reviewed quarterly | M |
| ANA-01.15 | Script loading is async, allowed by CSP through nonces or hashes, and does not block rendering | M |

## Detection

- `bash .agents/audit/scan.sh analytics` finds measurement ids, legacy ids, duplicate collectors, missing consent defaults and PII-like event parameters.
- Clean browser profile, consent rejected: the network panel must show no Google collection requests in basic mode.
- Walk a share link, a reset link and a signed-in screen: inspect the reported page location in the collection request.
- Review the property admin settings: retention, signals, data sharing, internal traffic, referral exclusions, linked products.

## Fix Recipes

Consent defaults first (before the Google tag loads):

```js
window.dataLayer = window.dataLayer || [];
function gtag(){ dataLayer.push(arguments); }
gtag('consent', 'default', {
  ad_storage: 'denied', analytics_storage: 'denied',
  ad_user_data: 'denied', ad_personalization: 'denied',
  wait_for_update: 500
});
// load the Google tag only after the user accepts (basic mode), then:
gtag('consent', 'update', { analytics_storage: 'granted' });
```

Report a sanitized location; send page views manually so route changes in a single-page app are covered:

```js
const DROP = ['token','code','session','share','key','email','reset','invite','otp'];
function safeLocation() {
  const u = new URL(location.href);
  DROP.forEach(k => u.searchParams.delete(k));
  u.pathname = u.pathname.replace(/\/[0-9a-f-]{8,}|\/[A-Za-z0-9_-]{16,}/g, '/:id');
  return u.origin + u.pathname + u.search;
}
gtag('config', 'G-XXXXXXXXXX', { send_page_view: false });
gtag('event', 'page_view', { page_location: safeLocation(), page_referrer: '' });
```

- Server-rendered frameworks: render the tag from a partial that checks the consent cookie server-side (Blade or template conditional) and loads the script with the page nonce.
- Next.js or similar: load through the framework's script component after consent; keep the sanitizer in one module used by the router change handler.
- Property settings: set retention, turn off signals and unused sharing, add internal-traffic and unwanted-referral rules, and use the property's data-redaction options for URL query parameters as a second layer (confirm the current admin path).
- Alternative: a self-hosted cookieless analytics tool when only traffic and conversions matter (`growth-baseline`, `GRW-00.6`).

## Verification

- Consent rejected: no Google requests; accepted: requests appear and carry the consent state.
- Test URLs with tokens and ids produce sanitized `page_location` values in the debug view.
- The debug view shows each planned event once with no personal parameters.
- A staging load does not appear in the production property.

## Anti-Patterns & Traps

- Sending `email` as an event parameter "for matching" (forbidden and a privacy incident).
- Reporting `location.href` raw on pages whose URL is a secret (share links, reset links).
- Both a hard-coded tag and a Tag Manager tag counting the same pages.
- Leaving retention at the default or maximum without a decision, then not documenting it.
- Consent banner that does not actually block the tag.

## Remediation Prompt

`prompts/remediation/27-google-analytics.md`
