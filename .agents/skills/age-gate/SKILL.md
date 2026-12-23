---
name: age-gate
description: Implement a neutral age screen and minor-protection rules at sign-up, onboarding and in apps or games with ads (COPPA, GDPR Art. 8, Chile Ley 21.719, Play Families). Read before touching registration, OAuth onboarding or ad SDK configuration.
metadata:
  kind: guardrail
  pack: legal
---

# Age Gate Guardrail

## Purpose & Scope

Prevent collecting personal data from children without the consent regimes that apply to them. COPPA (US, under 13) does not literally mandate an age gate for general-audience services, but a neutral age screen is the standard way to avoid collecting children's data and to avoid "actual knowledge" claims. Amended COPPA Rule compliance has been required since 2026-04-22 (separate parental consent for third-party disclosure, written retention policy, written security program). Civil penalties reach USD 53,088 per violation (FTC 2025 levels still apply in 2026).

## Applies When

Accounts exist, the audience may include minors, the product is a game or app with ads, or personalized features are used. B2B-only products still record an 18+ representation in the terms.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-01.1 | Sign-up shows a neutral age screen (date of birth or year) before any other personal data is collected; no hint of the threshold, no pre-selected value | H |
| LEG-01.2 | Under-threshold users are blocked, any partial data is deleted, and a retry block (cookie plus hashed email or device marker) prevents trivial re-entry | H |
| LEG-01.3 | Thresholds are configuration per jurisdiction (default 14: covers COPPA 13 and Chile 14; EU member states vary 13 to 16; confirm with counsel) | M |
| LEG-01.4 | Store only the outcome (over-threshold flag, gate version, timestamp), not the birth date, unless a feature needs it | M |
| LEG-01.5 | OAuth sign-ups (Google) also pass the age screen before the account becomes active | H |
| LEG-01.6 | Terms contain an age representation accepted with an unchecked checkbox; the service is not marketed to children unless built for it | M |
| LEG-01.7 | Actual-knowledge path: support or profile data revealing a minor triggers account deletion and data purge | M |
| LEG-01.8 | Ads and games: child-directed or under-age treatment flags set when age is unknown or under threshold; no personalized ads for minors; store target-audience declaration matches the gate | H |
| LEG-01.9 | No behavioral tracking, third-party disclosure or push marketing for users under threshold | H |

## Detection

- `bash .agents/audit/scan.sh agegate` lists registration entry points and whether any age keyword exists.
- Read the sign-up controller, OAuth callback and onboarding screens; confirm order of operations.
- Android: grep manifest and Gradle for ad SDKs (`play-services-ads`, `AdMob`) and request-configuration flags.

## Fix Recipes

- Laravel validation: `'birth_date' => ['required', 'date', 'before_or_equal:'.now()->subYears(config('compliance.min_age'))->toDateString()]`; persist only `age_verified_at` and `age_gate_version`.
- Next.js or Node with Zod: `z.coerce.date().refine(d => d <= subYears(new Date(), MIN_AGE))`; reject on the server, never only in the UI.
- Retry block: set an httpOnly cookie `ag_blocked=1` for 24 hours and store a salted hash of the email in a `blocked_signups` table.
- Android ads: set request configuration for child-directed and under-age treatment according to the SDK documentation; keep a single `AgePolicy` object that every ad call reads.

## Verification

- Test: sign-up with a birth date under the threshold returns an error, creates no user row, sets the retry cookie.
- Test: Google OAuth callback for a new email redirects to the age screen before creating the session.
- Manual: the page never states the threshold before the user enters a date.

## Anti-Patterns & Traps

- A checkbox saying "I am over 13" that is pre-ticked or visible with the threshold in the same sentence as a "continue" shortcut.
- Gating only in JavaScript.
- Keeping the date of birth "just in case".
- Forgetting social login and mobile onboarding.

## Remediation Prompt

`prompts/remediation/01-age-gate.md`
