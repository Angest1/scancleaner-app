---
name: compliance-gate
description: Orchestrate a full compliance and security pass or a pre-release gate - run scoping, execute every applicable guardrail, collect evidence, rate severity, list human-only actions and produce one report. Read before a launch, a quarterly review, or when onboarding a legacy project to the guardrail packs.
metadata:
  kind: guardrail
  role: router
  pack: ops
---

# Compliance Gate Guardrail

## Purpose & Scope

Runs the guardrails in a fixed order, records evidence and produces a single report that a human can sign off. It is also the place where non-code obligations are tracked (registrations, contracts, counsel review, insurance), because no code change can satisfy them.

## Applies When

Pre-launch, quarterly review, after a major feature, when adopting the packs into an existing project, or before enabling payments or marketing.

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-00.1 | `docs/compliance-profile.md` is current (`compliance-scoping`) before any other step | H |
| OPS-00.2 | All applicable guardrail skills have a recorded status (pass, fail, accepted risk with owner and date, not applicable with reason) | H |
| OPS-00.3 | Critical findings block release; high findings need an owner and a date; accepted risks are written and reviewed every quarter | H |
| OPS-00.4 | The report is stored outside tracked source or in an ignored directory when it contains vulnerability details (`.agents/remediation-reports/`) | M |
| OPS-00.5 | Human-only actions are listed with an owner: DMCA agent registration and renewal, vendor DPAs, counsel review of terms and privacy policy, trademark filing, insurance, rotation of exposed keys at providers | H |
| OPS-00.6 | Re-audit cadence is set: quarterly, plus on changes to auth, payments, tracking, uploads or markets | M |

Run order (secrets first because exposed credentials may need immediate rotation):

1. `test-integrity`, `test-evidence` (honest tests first: every later fix needs trustworthy evidence)
2. `key-hygiene`, `supply-chain-hygiene`
3. `rate-limiting`, `input-hardening`, `auth-hardening`, `tenant-isolation`
4. `endpoint-inventory`, `web-hardening`, `storage-uploads`, `cache-realtime`, `payments-security`
5. `logging-audit`, `monitoring-incident`, `container-vps-hardening`, `android-hardening`
6. Legal: `age-gate`, `third-party-privacy`, `tracking-consent`, `email-compliance`, `billing-disclosure`, `ip-dmca`, `privacy-program`, `legal-pages-consent`
7. Integrations, when the profile lists them: `meta-platform`, `whatsapp-embedded-signup`, `whatsapp-messaging`, `ai-providers`, `ai-chatbots`
8. Growth, when the profile lists them: `google-analytics`, `google-adsense`, `seo-search-console` (after the legal skills so consent exists first)
9. Data loss, when the project deletes, purges or overwrites data: `destructive-operations`
10. Desktop, when the project ships a desktop app: `desktop-app-hardening`, `local-privilege-ipc`, `desktop-release`
11. Interface, when the project has one: `design-baseline`, `accessibility-review`
12. `security-audit` (full mode) for the deep pass

## Detection

Use `bash .agents/audit/scan.sh all` for a first sweep, then each skill's detection steps. Delegate independent skills to separate sessions when the agent supports it; each session writes its own report file.

## Fix Recipes

Fix in severity order, smallest diffs first, one concern per change set. Do not mix remediation with feature work.

## Verification

Re-run the scanners and tests after fixes; the report records before and after evidence. Use `templates/remediation-report.md` as the report shape.

## Anti-Patterns & Traps

- Declaring compliance because the code passes; legal text and contracts still need counsel.
- Reports that list findings without owners.
- Running every prompt in one overloaded conversation instead of one per skill.

## Remediation Prompt

`prompts/remediation/00-run-all.md`
