---
name: minimal-change
description: Choose the smallest complete change that fully solves the task by climbing a reuse-first decision ladder, and refuse speculative code. Read before writing any code, adding a dependency, or when a diff starts to grow.
---

# Minimal Change Skill

## Purpose & Scope

Decide *what* belongs in the diff: reuse before adding, platform before dependency, one readable line before an abstraction. Complements `.agents/skills/implementation` (how to write it). Adapted from MIT-licensed `ponytail` (DietrichGebert) and `Minimal Change Engineer` (msitarzewski/agency-agents).

## When to Use

- Before writing/changing code, adding a dependency, flag, wrapper, or abstraction, or when a diff starts growing beyond the task.

## Preconditions & Inputs

- Task statement / acceptance criteria and read access to target code, callers, tests, fixtures, and config.

## Discovery Phase

1. Read the task and affected code.
2. List every required touchpoint (callers, tests, fixtures, config, exports, public contracts, docs) and potential breakage — that is scope; extra features are not.
3. Search for an existing helper, component, or pattern that already solves part of the problem.

## Workflow & Method

Climb the decision ladder and take the **first** option that fully works:
1. **Skip** unrequested features/options (name them in one line).
2. **Reuse** existing codebase helpers/patterns as neighbors do.
3. **Platform/stdlib** feature (unless the repo wraps it).
4. **Already-installed dependency** (never add a package for a few lines; see `dependency-audit`).
5. **One readable line** (must not require decoding).
6. **Minimum code that works** + one check.

Rules while writing:
- Finish every caller, test, and fixture the change breaks.
- No speculative abstractions, flags, or "for later" wrappers; extract at the 4th occurrence, not the 2nd.
- Deletion beats addition; fix bug root causes once in shared code after inspecting all callers.
- Preserve validation/error handling when moving code; pick the edge-case-safe option on ties.
- Mark known shortcut limits with `shortcut: <limit>, <when to upgrade>`; report out-of-scope findings as follow-ups.

## Outputs & Artifacts

- Smallest complete diff + required tests/fixtures + 1–2 line closing note on anything skipped or risky.

## Safe Actions & Guardrails

Never cut, however small the diff: boundary validation, data-loss error handling, security controls, accessibility, or explicit user requirements. Ask before assuming a larger scope on ambiguous requests.

## Validation & Verification

- Audit every changed line: delete any line not required by the task.
- Non-trivial new logic (branch, loop, parser, money, security, script) gets at least one test/assert; run the native pipeline (`implementation`) and report real output.

## Failure Handling & Rollback

- Diagnose check failures with `debugging` before widening the diff.
- If the diff outgrew the task, split out-of-scope work into a follow-up without dropping user edits.

## Success Criteria

- Every changed line traces to the task; zero speculative dependencies/abstractions; all affected callers/tests updated; skipped items named.

## Anti-Patterns & Traps

- "While I'm here" refactors/reformatting; defensive code for impossible cases; skipping broken callers/tests in the name of minimalism; speculative config flags; cryptic one-liners.

## Lightweight Variant

For a one-file fix: confirm no helper exists, fix the root cause, check callers, add one regression check, note anything skipped.
