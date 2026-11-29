---
name: code-review
description: Perform comprehensive peer reviews, evaluate blast radius, detect code smells, verify architectural compliance, and ensure clean diff hygiene. Read before submitting PRs or concluding tasks.
---

# Code Review & Diff Hygiene Skill

## Purpose & Scope

Conduct rigorous, objective, and constructive code reviews. This skill guides the evaluation of pull requests, commits, and diffs for correctness, architectural alignment, test completeness, security implications, maintainability, performance impact, and diff hygiene.

## When to Use

- Before marking any implementation task as complete.
- When performing a self-review or peer review of a pull request / branch diff.
- When auditing code changes against project standards and `AGENTS.md`.
- Before merging changes into main or production branches.

## Preconditions & Inputs

- Git diff or list of modified/created files (`git diff`, `git status`).
- Technical specification (`SPEC.md`) and requirements.
- Core rules and invariants defined in `AGENTS.md`.

## Discovery Phase

1. **Inspect Full Workspace Diff**: Run `git diff` or compare branch changes against target base.
2. **Review Modified File List**: Identify all touched files, looking for accidental modifications, stray formatting changes, or untracked temporary files.
3. **Verify Linked Issues / Tasks**: Match every change in the diff to an explicit requirement or plan item.

## Workflow & Method

```mermaid
flowchart TD
    A["Generate Diff (git diff)"] --> B["Inspect Blast Radius & File Scope"]
    B --> C["Verify Correctness & Spec Alignment"]
    C --> D["Check Architectural Boundaries & Layering"]
    D --> E["Audit Security & Error Invariants"]
    E --> F["Review Test Coverage & Edge Cases"]
    F --> G["Check Code Style & Diff Hygiene"]
    G --> H["Formulate Review Findings & Verdict"]
```

1. **Evaluate Scope & Blast Radius**:
   * Are the changes strictly focused on the task?
   * Are there unexpected modifications to unrelated modules, lockfiles, or config files?
2. **Check Correctness & Specification Alignment**:
   * Does the code faithfully implement the specification in `SPEC.md`?
   * Are all edge cases and error conditions handled properly?
3. **Verify Architectural Integrity**:
   * Are layer boundaries respected (no direct DB calls from UI, no infrastructure imports in domain)?
   * Is business logic centralized in a single source of truth?
4. **Audit Security & Invariants**:
   * Are all inputs validated and bounded at system entry points?
   * Are secrets properly handled via environment variables (no hardcoded secrets)?
   * Are database operations properly scoped (e.g., tenant checks, authorization guards)?
5. **Evaluate Test Coverage**:
   * Are there automated tests validating the new behavior?
   * Are regression tests included for any bug fixes?
6. **Diff Hygiene & Code Cleanliness**:
   * No commented-out code, orphaned TODOs, or stray debug statements (`console.log`, `dbg!`, `print`).
   * Clean formatting adhering to project standards.

## Outputs & Artifacts

- **Code Review Report**: Structured review summary categorized by:
  * **Blockers / Critical**: Must be fixed before merge (security vulnerabilities, broken contracts, missing tests).
  * **Warnings / Improvements**: Recommended improvements (performance optimizations, naming clarity).
  * **Praise / Verified Invariants**: Confirmed strengths and verified test results.

## Safe Actions & Guardrails

- **Do Not Approve Unverified Diffs**: Never approve code without seeing passing test execution output.
- **Do Not Nitpick Subjective Styling**: Focus on architecture, correctness, and security over personal stylistic preferences if linters already pass.

## Validation & Verification

- Verify that the native project pipeline passes cleanly:
  `Format → Lint → Typecheck → Test → Build`
- Ensure all comments and documentation reflect actual code behavior.

## Failure Handling & Rollback

- If critical blockers are identified: outline the exact remediation steps and re-run review after fixes are applied.
- If the diff contains excessive unrelated changes: split the PR or revert the tangential modifications.

## Success Criteria

- Zero critical blockers or unhandled regressions.
- Complete alignment with `AGENTS.md` and `SPEC.md`.
- Verifiable test proof and clean diff hygiene.

## Anti-Patterns & Traps

- **Rubber-Stamping**: Approving changes without inspecting the diff or running tests.
- **Megabyte Diffs**: Reviewing 5,000-line diffs with mixed features and refactorings.
- **Ignoring Warnings**: Merging code with unresolved linter or compiler warnings.
- **Subjective Bikeshedding**: Arguing over formatting preferences when automated formatters exist.

## Lightweight Variant

For small patches:
- Run `git diff`, check for accidental edits/console logs, run tests, verify green.
