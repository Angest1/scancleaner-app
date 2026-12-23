---
name: adaptive-workflow
description: Proportional triage gate (Authorize -> Explore -> Classify -> Execute -> Verify) combining ODD (Organic Driven Development) for small and medium changes with mandatory Full SDD for high-risk or architectural work. Read before creating specs or editing any code.
---

# Adaptive Workflow Skill (Hybrid SDD + ODD)

## Purpose & Scope

Prevent under-specification on high-risk work and spec theater on small/medium changes. Routes every request through **Authorize → Explore → Classify → Execute → Verify** into **Tier 0–3** while keeping all applicable guardrails active.

## When to Use

- At the start of every task, before creating specs, plans, or code edits.
- Whenever scope shifts mid-task and may require a delta update or tier escalation.

## Preconditions & Inputs

- Verbatim user request, repository read access, `AGENTS.md`, and applicable guardrail routers.

## Discovery Phase

1. **Gate 1 — Authorize**: Questions, explanations, diagnoses, and reviews default to **Tier 0 (Read-Only)**; zero file writes without an explicit edit order.
2. **Gate 2 — Explore**: Read affected files, callers, tests, and manifests before classifying. Never guess tier or blast radius from the prompt alone.
3. **Gate 3 — Escalation Scan**: Check the Tier 3 Escalation Matrix and identify every guardrail router matching the files to touch.

## Workflow & Method

| Tier | Mode | Entry Condition | Workflow |
|---|---|---|---|
| **Tier 0** | Read-Only | No explicit edit order (question, diagnosis, review) | Read-only inspection + `debugging` (if diagnosing) + `response-protocol`. Zero writes. |
| **Tier 1** | ODD Inline | Prompt + `git diff` alone suffice to resume/verify, AND zero Tier 3 triggers | Skip SDD docs. Execute with `minimal-change` + `implementation` + `testing` (`test-integrity` / `red-green.sh`) + `response-protocol`. |
| **Tier 2** | ODD Feature Spec | Multi-file/medium change where `git diff` alone is insufficient, AND zero Tier 3 triggers | Create **one** living doc from `templates/feature-spec.md` (verbatim `>` request + acceptance/verification commands + atomic tasks). On scope change, apply a targeted edit + 1-line `## Delta Log` entry; never regenerate the whole doc. |
| **Tier 3** | Full SDD | **Mandatory** when any trigger below applies, regardless of diff size | `project-discovery` → `brainstorming`/`grill-me` → `requirements` → `specification` → `architecture` → `planning` → `phase-orchestration` (if multi-session) → `implementation` → `testing` → audit/release. |

**Tier 3 Mandatory Escalation Triggers** (escalate immediately if touched):
1. Database schemas or irreversible migrations.
2. Public API contracts, shared DTOs, or external webhooks.
3. Auth, authz, multi-tenant isolation, payments, secrets, or destructive ops (`hardening-baseline`, `destructive-operations`).
4. Legal, privacy, consent, or data-subject obligations (`compliance-scoping`).
5. New services/modules, architectural boundary changes, or greenfield/multi-session builds (`architecture`, `phase-orchestration`).

**Gate 4 — Verify with Evidence**: Run native checks (`format → lint → typecheck → test → build`) in the foreground, prove fail-to-pass (`red-green.sh`) on testable behavior changes, and report executed vs. skipped checks (`response-protocol`).

## Outputs & Artifacts

- **Tier 0**: Direct answer/diagnosis (zero edits).
- **Tier 1**: Minimal verified `git diff` + regression test + evidence summary.
- **Tier 2**: One living `feature-spec.md` (updated by delta) + verified code/tests + evidence.
- **Tier 3**: Standard SDD artifacts (`requirements.md`, `specification.md`, `architecture.md`/ADRs, `implementation-plan.md`, phase handoffs).

## Safe Actions & Guardrails

- **ODD reduces ceremony, never compliance**: All applicable guardrails remain blocking in Tier 1–2.
- **Escalate upward, never downward**: If a Tier 3 trigger surfaces mid-task, pause edits and escalate.
- **Verbatim fidelity in Tier 2**: Quote the user request verbatim (`>`); never paraphrase constraints away.

## Validation & Verification

- Tier matches both the Diff Test and Tier 3 Escalation Matrix.
- Tier 2 specs pass `odd-feature-spec-structure` (`## Verbatim Request` with `>` and `## Acceptance & Verification Commands`).
- Native verification pipeline executed in foreground with exact counts reported.

## Failure Handling & Rollback

- **Misclassified tier**: Promote Tier 1 → Tier 2 (`feature-spec.md`) or Tier 3 (Full SDD) before further edits.
- **Verification failure**: Diagnose with `.agents/skills/debugging/SKILL.md` before widening the diff.

## Success Criteria

- Zero file writes on Tier 0 requests; zero speculative docs on Tier 1–2; zero silent downgrades of Tier 3 work; real verification evidence on every edit.

## Anti-Patterns & Traps

- Spec theater on one-liners; downgrading auth/schema/payment work because the diff is small; unrequested edits on Tier 0; paraphrasing Tier 2 requests; regenerating whole specs instead of delta updates.

## Lightweight Variant

Tier 0: answer directly with `response-protocol` and zero writes. Single-file Tier 1 fix with no Tier 3 triggers: read file/callers, apply `minimal-change`, prove fail-to-pass, report command output.
