---
name: privacy-program
description: Build the working privacy program - data inventory, accurate privacy policy, data-subject rights endpoints, retention jobs, processor contracts, breach response, location and employee-monitoring rules. Read before collecting new personal data, adding a vendor, or preparing for Chile Ley 21.719, LGPD, GDPR or CCPA.
metadata:
  kind: guardrail
  pack: legal
---

# Privacy Program Guardrail

## Purpose & Scope

Privacy law is enforced against what the system actually does, so the inventory, the policy, the code and the vendor list must agree. Chile's Ley 21.719 has a legal in-force date of 2026-12-01 and creates a data-protection agency; reported fines reach 20,000 UTM for the gravest infractions, with a transition period of warnings for small businesses. A government bill filed 2026-09-01 proposes moving the date to 2027-12-01; it must pass before it takes effect, so build to the standard now. The breach-notification model is prompt notice to the agency, and to affected people for sensitive data, minors under 14 and financial data.

## Applies When

Any personal data is collected, stored, shared or analyzed: accounts, emails, payments, IPs, device ids, GPS tracks, driver or employee data.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-07.1 | `docs/privacy/data-inventory.md` lists each data category: purpose, legal basis, storage, retention, processors, transfers, access roles | H |
| LEG-07.2 | The privacy policy matches the inventory and names the controller, contact channel, purposes, bases, recipients, transfers, retention, rights and update log; it is linked at sign-up and in the footer | H |
| LEG-07.3 | Self-service rights: export (machine-readable) and delete-account endpoints, plus a channel for rectification, objection, blocking and portability, with identity checks, a request log and a 30-day response target | H |
| LEG-07.4 | Deletion cascades to databases, object storage, caches, search indexes and queued jobs; backups age out within a documented window | H |
| LEG-07.5 | Scheduled retention jobs purge expired data (tracking points, sessions, logs, inactive accounts, expired share links, free-tier history) | M |
| LEG-07.6 | Each vendor that touches personal data has a signed DPA and is listed with region and transfer mechanism; the policy lists categories of processors | H |
| LEG-07.7 | `docs/incident-response.md` defines detection, severity, notification triggers and timelines (agency, customers, users) and a breach register | H |
| LEG-07.8 | Location and monitoring data: purpose limited to the active session, visible in-app indicator, stops at session end, short retention, no tracking outside work context, employer notice reviewed by labor counsel | H |
| LEG-07.9 | Minimization: fields not needed are not collected; precise coordinates, birth dates and free-text notes are justified or dropped | M |
| LEG-07.10 | Sensitive data (health, biometrics, union, religion, minors) is not collected by default; any exception needs explicit consent and heightened protection | H |
| LEG-07.11 | As a SaaS processor for business customers, a data processing addendum is offered and the roles (controller or processor) are stated in the terms | M |

## Detection

- Search schemas and migrations for personal fields; list every `Log::`, analytics call and queue payload that contains them.
- List outbound hosts and SDKs to derive the vendor list (`scan.sh third-party`, `scan.sh trackers`).
- Check for export and delete endpoints in the route inventory.

## Fix Recipes

- Inventory table columns: category, fields, purpose, legal basis, location, retention, processor, transfer, owner.
- Deletion job: `DeleteAccountJob` fans out to storage, caches and third-party deletions and records completion.
- Retention: a daily scheduled command per dataset with its period in config, covered by a test with fixture timestamps.
- AI providers and Meta platform services are processors: DPAs, region and retention settings, and the processor role toward business customers are covered by `ai-providers`, `meta-platform` and `whatsapp-embedded-signup`.
- Tracking sessions: delete GPS points after the configured period (for example 30 days after the session ends) and expire share codes automatically.

## Verification

- Export returns everything in the inventory for a test user; delete leaves no rows, objects or cache keys (test asserts it).
- Policy review: every processor in `docs/third-parties.md` appears in the policy.
- Retention test advances the clock and asserts purge.

## Anti-Patterns & Traps

- A policy copied from a template that describes processing you do not perform.
- Delete implemented as a soft flag only.
- GPS history kept indefinitely "for analytics".
- Ignoring backups in the deletion story.

## Remediation Prompt

`prompts/remediation/12-privacy-program.md`
