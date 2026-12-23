---
name: legal-pages-consent
description: Publish and version the required legal pages (terms, privacy, cookies, refunds, DMCA, contact identity), capture clickwrap acceptance with proof, avoid dark patterns, add branded error pages and security.txt. Read before launching a site, changing legal text or the sign-up and checkout flows.
metadata:
  kind: guardrail
  pack: legal
---

# Legal Pages and Consent Guardrail

## Purpose & Scope

Terms that were never clearly accepted are hard to enforce, and consumer law polices adhesion contracts and abusive clauses. Evidence of acceptance, versioned documents and honest UX are cheap to build and decisive in disputes. Counsel approves the wording; engineering supplies the mechanics.

## Applies When

A public site or app exists, accounts or purchases exist, or legal text changes.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-08.1 | Public pages exist and are linked in a footer on every page: Terms, Privacy, Cookies, Refund and Cancellation, Acceptable Use (if UGC), DMCA (if UGC), Contact with legal entity identity | H |
| LEG-08.2 | Acceptance is clickwrap: unchecked checkbox with links at sign-up and checkout, not "by using this site" alone | H |
| LEG-08.3 | Acceptance is recorded per user: document, version hash, timestamp, hashed IP, user agent | H |
| LEG-08.4 | Each document shows an effective date and changelog; material changes force re-acceptance | M |
| LEG-08.5 | For Chilean consumers: Spanish text, price in CLP with IVA, SERNAC-compatible clauses, no abusive clauses (confirm with counsel) | M |
| LEG-08.6 | Terms cover governing law and forum, liability limits compatible with consumer law, acceptable use, termination, IP license, advisory nature of outputs (routes, schedules) and, for business customers, the processor role | M |
| LEG-08.7 | Dark patterns are absent: symmetric choices, no pre-ticked consents, no fake urgency, no confirmshaming | M |
| LEG-08.8 | Branded custom error pages (404, 403, 419, 429, 500, 503) return the correct status code, show no internals, include helpful links and `noindex` | L |
| LEG-08.9 | `/.well-known/security.txt` with a contact and policy (RFC 9116) and a vulnerability disclosure policy | L |
| LEG-08.10 | Accessibility statement and automated accessibility checks in CI (`accessibility-review`) for markets with accessibility law | L |

## Detection

- Fetch `/terms`, `/privacy`, `/cookies`, `/refunds`, `/legal/dmca`, `/.well-known/security.txt`; check footer links with a crawler or Playwright.
- Read sign-up and checkout code for the consent checkbox and the acceptance write.
- Request `/definitely-missing` and `/` with a forced error; confirm status codes and bodies.

## Fix Recipes

- `legal_documents(slug, version, hash, effective_at)` and `legal_acceptances(user_id, slug, version_hash, accepted_at, ip_hash, user_agent)`; a middleware redirects to a re-acceptance screen when a newer required version exists.
- Laravel error views in `resources/views/errors/{404,403,419,429,500,503}.blade.php`; Next `not-found.tsx`, `error.tsx`, `global-error.tsx`.
- Footer component owns the legal links so one change updates every page.

## Verification

- Test: sign-up without the checkbox fails; with it, an acceptance row exists.
- Test: bumping a document version triggers the re-acceptance gate.
- Status codes and `noindex` verified with `curl -I`.

## Anti-Patterns & Traps

- Browsewrap footers as the only acceptance.
- Soft 404s (status 200 with a "not found" body).
- Legal pages hosted by a third party that can change them silently.
- Terms promising SLAs the infrastructure cannot meet.

## Remediation Prompt

`prompts/remediation/13-legal-pages-clickwrap.md`
