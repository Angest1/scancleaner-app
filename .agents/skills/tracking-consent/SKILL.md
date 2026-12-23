---
name: tracking-consent
description: Eliminate session replay and consentless tracking (analytics, pixels, chat widgets, error-tracker replay) and implement a compliant cookie and consent system with GPC support. Read before adding any analytics, pixel, replay, chat or consent banner change.
metadata:
  kind: guardrail
  pack: legal
---

# Tracking and Consent Guardrail

## Purpose & Scope

California's CIPA is used to sue sites for session replay, tracking pixels, cookies and chat transcripts. Statutory damages are USD 5,000 per violation, and roughly 4,000 such suits had been filed by mid-2026. California SB 690 passed the legislature on 2026-08-28 but, as narrowed, only removes private claims under the pen-register provision (section 638.51); wiretap claims (section 631) are untouched. Confirm its signature status. Federal wiretap claims pair with state claims. The safe default is: no replay, nothing fires before consent, and prefer cookieless first-party analytics.

## Applies When

Any analytics, advertising, pixel, heatmap, replay, live chat, A/B testing, error tracker or consent banner exists or is planned.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-03.1 | Session replay, heatmaps and keystroke capture are removed; if ever needed: opt-in consent first, all inputs masked, DPA signed, disclosed | C |
| LEG-03.2 | Error trackers run with replay disabled, PII sending disabled and a scrubbing hook (`sendDefaultPii` off, `beforeSend` redaction) | H |
| LEG-03.3 | No analytics or marketing pixel loads or sends before consent; the default is first-party cookieless analytics | H |
| LEG-03.4 | Chat widgets and transcripts show a recording notice before the first message and are consent-gated if third-party | M |
| LEG-03.5 | Banner offers Accept and Reject with equal prominence, no pre-ticked boxes, granular categories, no cookie wall, no scroll-as-consent | H |
| LEG-03.6 | Consent is recorded (anonymous id, timestamp, banner version, choices), expires or re-prompts at most every 12 months, and can be withdrawn from a footer link | M |
| LEG-03.7 | Global Privacy Control (`Sec-GPC: 1`, `navigator.globalPrivacyControl`) is honored as an opt-out of sale, share and targeted ads | M |
| LEG-03.8 | `docs/cookies.md` inventories every cookie and storage key (name, purpose, duration, party, category) and matches the cookie policy | M |
| LEG-03.9 | Mobile SDKs (Firebase Analytics, Crashlytics, ads) start disabled until consent where required; a consent platform (UMP or equivalent) is wired | H |
| LEG-03.10 | The consent banner is checked automatically before each release that touches it: it does not cover floating controls or leave the viewport, reject and accept are equally prominent (same size and colors), after reject no third-party host is contacted on later pages, after accept consent starts as `denied` and is then updated, and no tracked URL or data layer entry carries email, tokens or click ids | H |

## Detection

- `bash .agents/audit/scan.sh replay` and `bash .agents/audit/scan.sh trackers`.
- Search for tag managers: a container can load anything; inspect it or remove it.
- Browser: open the site with a clean profile, reject all, and watch the network panel; nothing non-essential may fire.
- Automated: `node .agents/skills/tracking-consent/scripts/consent-check.mjs --base <origin> --banner <selector> --reject <selector> --accept <selector> --reopen <selector>` (headless Chrome, analytics hosts blocked; it clicks only the banner's buttons; exit code 1 on any FAIL).

## Fix Recipes

- Gate scripts with a consent store: render `<script type="text/plain" data-consent="analytics">` and let the consent manager swap the type on opt-in.
- Cookieless analytics: self-hosted Plausible, Umami or Matomo without cookies and with IP truncation.
- Sentry (JS): `Sentry.init({ sendDefaultPii: false, replaysSessionSampleRate: 0, replaysOnErrorSampleRate: 0, beforeSend(e){ /* strip emails, tokens, coordinates */ return e } })`.
- Laravel Blade: `@if (consent('analytics')) ... @endif` backed by a signed first-party cookie read in middleware.
- GPC: read the request header server-side and set the consent default to denied.
- Meta Pixel, Facebook SDK and Conversions API rules: `meta-platform` (`MET-01.11`).
- Google-specific rules (Consent Mode v2 signals, certified consent platform for AdSense in the EEA, UK and Switzerland): `google-analytics` and `google-adsense`.

## Verification

- Scanner reports no replay libraries; production bundle grep for `rrweb`, `hotjar`, `clarity`, `fullstory`, `logrocket` is empty.
- A Playwright test with consent rejected asserts zero requests to non-essential hosts.
- The GPC header test flips the default.

## Anti-Patterns & Traps

- "Anonymized" session replay still records keystrokes and page content.
- Reject buttons buried in a second layer.
- Loading the pixel and "pausing" it: the request already left.
- Tag manager containers edited outside the repo.

## Remediation Prompt

`prompts/remediation/03-tracking-session-replay.md`
