---
tier: 2
status: draft | in-progress | verified | done
branch_or_scope: "[branch-name or module/area]"
related_guardrails: "[none | hardening-baseline | design-baseline | test-integrity | ...]"
---

# Feature Spec: [Short Feature or Refactor Title]

> **ODD Tier 2 — Single Living Document** (see `.agents/skills/adaptive-workflow/SKILL.md`).
> Keep this file concise. When requirements shift mid-task, edit only the affected clause + task and append one line to `## Delta Log`.

## Verbatim Request

> [Paste the user's exact request here verbatim without paraphrasing, summarizing, or dropping constraints.]

## Scope & Non-Goals

### In Scope
- [Concrete behavior or module change directly required by the verbatim request]
- [Affected files, callers, or tests]

### Non-Goals (Explicitly Out of Scope)
- [Adjacent refactor, feature, or optimization deliberately excluded]
- [Any Tier 3 concern — if discovered, stop and escalate to Full SDD]

## Acceptance & Verification Commands

- [ ] **AC-1**: [Observable, verifiable outcome]
  - Command: `<native test / lint / typecheck command>`
- [ ] **AC-2**: [Observable, verifiable outcome]
  - Command: `<native build / fail-to-pass red-green command>`

## Tasks

- [ ] `[path/to/file-a]` — [Atomic change linked to AC-1]
- [ ] `[path/to/file-b]` — [Atomic change linked to AC-2]
- [ ] `[path/to/test-file]` — [Regression or behavior test proving fail-to-pass]

## Delta Log

| Date | Clause / Task Affected | Change Summary |
|---|---|---|
| YYYY-MM-DD | Initial | Captured verbatim request and initial scope. |
