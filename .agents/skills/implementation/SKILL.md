---
name: implementation
description: Write clean, modular, maintainable code following established patterns, minimal diffs, test-driven steps, and single source of truth. Read when writing or modifying code files.
---

# Code Implementation Skill

## Purpose & Scope

Write clean, well-typed, maintainable code that matches local conventions, keeps diffs minimal, avoids phantom dependencies, and stays continuously testable.

## When to Use

- When writing new code, modifying existing source files, implementing `PLAN.md` tasks, or refactoring under test coverage.

## Preconditions & Inputs

- Clear task objective (Tier 1–2) or approved spec/plan (Tier 3) and native verification commands (`project-discovery`).

## Discovery Phase

1. Read target files and neighboring modules for local naming, error-handling, export, and formatting conventions.
2. Locate existing tests covering the target code.
3. Verify every required dependency exists in project manifests (`package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, etc.).

## Workflow & Method

1. **Test-First (Red → Green)**: Add or update a failing test for the target behavior, verify it fails for the expected reason, then write the minimal code to pass.
2. **Minimal, Modular Diffs**: Follow SRP and SSOT; never mix unrelated refactors or formatting churn into feature work.
3. **Strict Types & Boundary Validation**: Avoid `any`/unsafe casts; validate inputs at module/system boundaries; prefer pure functions and immutability where idiomatic.
4. **Explicit Error Handling**: Use typed domain errors or explicit error returns; handle all async rejections.
5. **Hygiene**: Remove dead code, unused imports, temporary logs, and TODOs. Comments explain *why*, never *what*.

## Outputs & Artifacts

- Minimal modified/created source files, corresponding automated tests, and foreground verification output.

## Safe Actions & Guardrails

- Never invent APIs, helpers, or undeclared dependencies.
- Never overwrite or discard unrelated user code.
- Never hardcode secrets, keys, or tokens.
- Adhere to the project's native formatter and linter.

## Validation & Verification

- Run `Format → Lint → Typecheck → Test → Build` in the foreground and confirm zero regressions.

## Failure Handling & Rollback

- Diagnose failures with `.agents/skills/debugging`.
- Before reverting uncommitted changes (`git restore`), inspect the diff; if it includes user edits you did not make, undo only your own changes by hand or ask the user.

## Success Criteria

- Task requirements satisfied cleanly, matching repo conventions, with passing tests and zero lint/type/build errors.

## Anti-Patterns & Traps

- Unfocused multi-file diffs; phantom imports; happy-path-only code ignoring nulls/empty/error states; leftover `console.log`/`print()`/`debugger` statements.

## Lightweight Variant

For a 1-line or 1-function fix: edit the file, run its targeted test file and linter, confirm green.
