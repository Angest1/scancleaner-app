---
name: compliance-scoping
description: Router for the legal and privacy guardrails. Builds the project compliance profile (audience, jurisdictions, features) and selects which LEG controls apply. Read first whenever work touches sign-up, user data, email, payments, ads, analytics or public legal pages.
metadata:
  kind: guardrail
  role: router
  pack: legal
---

# Compliance Scoping Guardrail

## Purpose & Scope

Legal obligations are conditional. COPPA matters only if minors can plausibly use the product; a DMCA agent matters only if users can upload content; an unsubscribe link matters only if you send commercial email. This skill decides **which controls apply** before anyone builds or audits, and records the decision in `docs/compliance-profile.md` (template: `templates/compliance-profile.md`).

Default rule: when a fact is unknown, treat the control as applicable and flag the assumption.

## Applies When

- Starting a project, adding a feature that touches the rows below, or preparing a release.
- Auditing a legacy project: run this skill before any remediation prompt.

## Controls

The control index. Each row points to the guardrail skill that owns the detail.

| ID | Rule | Sev |
|---|---|---|
| LEG-00.1 | A current `docs/compliance-profile.md` exists and lists audience, jurisdictions, features and assumptions | H |
| LEG-00.2 | Every enabled feature in the profile maps to the guardrail skills below; unmapped features are flagged for counsel | M |
| LEG-00.3 | The profile is re-reviewed on each release that adds accounts, payments, tracking, uploads, messaging, AI or a new market | M |

Applicability matrix (feature in profile -> skills to run):

| Feature or fact | Skills |
|---|---|
| Accounts or sign-up | `age-gate`, `privacy-program`, `legal-pages-consent`, `auth-hardening` |
| Minors plausible, games, education | `age-gate` (strict), `tracking-consent`, `android-hardening` |
| Any external host contacted by the browser or app | `third-party-privacy` |
| Analytics, ads, pixels, chat widgets, replay | `tracking-consent`, `privacy-program`, `growth-baseline` |
| Google Analytics or Tag Manager | `google-analytics`, `tracking-consent` |
| AdSense or other website ads | `google-adsense`, `tracking-consent`, `age-gate` |
| Public website meant to appear in search | `seo-search-console`, `legal-pages-consent` |
| Marketing email, SMS or WhatsApp | `email-compliance` |
| Payments or subscriptions | `billing-disclosure`, `payments-security`, `legal-pages-consent` |
| User uploads or user-visible UGC | `ip-dmca`, `storage-uploads` |
| Maps, GTFS, open data, stock assets, fonts | `ip-dmca` (license inventory), `third-party-privacy` |
| Location, driver or employee monitoring | `privacy-program` (location section), `android-hardening` |
| Any personal data | `privacy-program`, `logging-audit` |
| Public website | `legal-pages-consent`, `web-hardening` |

Jurisdiction triggers (verify with counsel; dates move):

| Where users are | Frameworks to assume |
|---|---|
| Chile | Ley 19.628 as amended by Ley 21.719 (legal in-force date 2026-12-01; a bill filed 2026-09-01 proposes 2027-12-01), Ley 19.496 consumer law, Ley 21.663 cybersecurity framework (if designated operator) |
| Other LatAm | LGPD (Brazil), LFPDPPP (Mexico), Ley 25.326 (Argentina), Ley 1581 (Colombia), Ley 29733 (Peru) |
| United States | COPPA, CAN-SPAM, ROSCA and state auto-renewal laws, CIPA and state wiretap laws, DMCA, CCPA/CPRA by thresholds, ADA |
| EU or UK | GDPR or UK GDPR, ePrivacy cookie rules, DSA, European Accessibility Act |

## Detection

1. Discover features from code: routes, packages, env vars, SDKs (`bash .agents/audit/scan.sh all`).
2. Ask the human at most 8 closed questions for facts that code cannot reveal (target countries, minors, B2B or B2C, legal entity, email marketing, UGC, ads, employee monitoring).

## Fix Recipes

- Fill `templates/compliance-profile.md` into `docs/compliance-profile.md`.
- Create `docs/third-parties.md` (processor, purpose, data, region, DPA link) from the detection output.
- Open one issue or TODO per applicable guardrail skill that is not yet satisfied.

## Verification

- `docs/compliance-profile.md` exists, has no unresolved placeholders, and each applicable skill has a recorded status (pass, fail, not applicable with reason).

## Anti-Patterns & Traps

- Treating legal text as code: the profile guides engineering; counsel approves policies and terms.
- Marking a control not applicable without a written reason.
- Scoping once and never again: features drift.

## Remediation Prompt

`prompts/remediation/00-run-all.md`
