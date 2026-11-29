---
name: implementation
description: Write clean, modular, maintainable code following established patterns, minimal diffs, test-driven steps, and single source of truth. Read when writing or modifying code files.
---

# Code Implementation Skill

## Purpose & Scope

Execute code modifications and new feature development with high engineering precision. This skill guides the agent to author clean, well-typed, maintainable code that strictly respects existing conventions, minimizes diff churn, avoids phantom dependencies, and maintains continuous testability.

## When to Use

- When writing new code or modifying existing source files.
- When applying tasks from an approved implementation plan (`PLAN.md`).
- When implementing new endpoints, domain models, algorithms, UI components, or adapters.
- When refactoring existing modules under test coverage.

## Preconditions & Inputs

- Approved implementation plan (from `.agents/skills/planning`) or clear task objective.
- Technical specification and contracts (from `.agents/skills/specification`).
- Architecture guidelines and conventions (from `.agents/skills/architecture`).
- Native verification commands identified (from `.agents/skills/project-discovery`).

## Discovery Phase

1. **Inspect Target Files & Surrounding Code**: Read the files to be modified and their neighboring modules to understand local style (naming conventions, error handling idioms, export patterns, indentation, comment style).
2. **Locate Existing Tests**: Identify the test files that currently cover the target code or where new tests should be added.
3. **Verify Dependencies**: Confirm that all libraries or imports required are already present in project manifests (`package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, etc.).

## Workflow & Method

```mermaid
flowchart TD
    A["Select Planned Task"] --> B["Inspect Existing Patterns & Signatures"]
    B --> C["Write / Update Automated Tests (Test-First)"]
    C --> D["Implement Minimal Code Changes"]
    D --> E["Run Native Format & Lint Checks"]
    E --> F["Execute Tests & Verify Green Status"]
    F --> G["Clean Up Debug Artifacts & Temporary Logs"]
```

1. **Test-First / Test-Driven Approach**:
   * Author or update the failing unit/integration test reflecting the required behavior.
   * Verify that the test fails for the expected reason (Red).
2. **Minimal Focused Implementation**:
   * Write the simplest, cleanest code that satisfies the test and matches the specification (Green).
   * Follow the Single Responsibility Principle (SRP) and Single Source of Truth (SSOT).
   * Do not mix opportunistic refactoring or reformatting of untouched code into the change.
3. **Strict Type Safety & Explicit Contracts**:
   * Use strict typing where supported (avoid `any`, untyped pointers, or unsafe casting).
   * Validate all inputs at module and system boundaries.
   * Prefer immutable data structures and pure functions where appropriate.
4. **Structured Error Handling**:
   * Use typed domain errors or explicit error returns instead of bare generic exceptions.
   * Ensure asynchronous operations handle rejections/errors properly (e.g., `try/catch` or Result types).
5. **Cleanliness & Hygiene**:
   * Eliminate dead code, unused imports, temporary print/log statements, and TODO placeholders before completing the task.
   * Write comments that explain *why* non-obvious logic exists, never just stating *what* the code does.

## Outputs & Artifacts

- **Modified / Created Source Files**: High-quality code matching repository conventions.
- **Automated Tests**: Unit and integration tests validating the implementation.
- **Verification Evidence**: Clean output from lint, typecheck, and test runs.

## Safe Actions & Guardrails

- **Do Not Invent APIs**: Never assume helper functions or libraries exist without reading their definitions or manifest entries.
- **Do Not Overwrite User Code**: Never overwrite, delete, or discard existing functionality unless explicitly tasked to do so.
- **Preserve Existing Formatting**: Adhere to the project's formatting tools (`prettier`, `black`, `rustfmt`, `gofmt`, etc.).
- **No Hardcoded Secrets**: Never place API keys, passwords, or tokens in source code.

## Validation & Verification

- Run the full verification pipeline after implementation:
  `Format → Lint → Typecheck → Test → Build`
- Verify that both new and existing test suites pass with zero regressions.

## Failure Handling & Rollback

- If tests fail after code changes: inspect error output using `.agents/skills/debugging`.
- If changes become messy or introduce severe regressions: revert only your own edits and re-implement cleanly in smaller steps. Before discarding a file's uncommitted changes (e.g., `git restore <file>`), inspect its diff: if it also holds changes you did not make, undo your edits by hand or ask the user. Discarding is irreversible.

## Success Criteria

- All tasks from the plan implemented cleanly.
- Code matches project architectural patterns, naming conventions, and style.
- All automated tests pass with verifiable evidence.
- Zero linting, typechecking, or compilation warnings.

## Anti-Patterns & Traps

- **Massive Unfocused Diffs**: Modifying 30 files when only 2 were required for the task.
- **Phantom Imports**: Importing packages that are not listed in project manifests.
- **Ignoring Edge Cases**: Writing code only for the happy path and ignoring empty states, nulls, or network failures.
- **Leftover Debug Code**: Leaving `console.log`, `print()`, `dbg!()`, or mock bypasses in production code.

## Lightweight Variant

For simple 1-line or 1-function fixes:
- Edit the file, run the specific test file for that unit, confirm green, and run the linter.
