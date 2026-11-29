---
name: test-integrity
description: Router and core rules for honest tests - no tautological, vacuous or over-mocked tests, fail-to-pass proof for every behavior test, no weakening or skipping failing tests to get green, no test-aware production code, no invented test results. Read before writing, changing, skipping, deleting or reporting on any test, snapshot, test configuration or CI test step.
metadata:
  kind: guardrail
  role: router
  pack: quality
---

# Test Integrity Guardrail

## Purpose & Scope

A test is evidence. A test that cannot fail, that mirrors the code it checks, or that was edited until it passed is worse than no test: it manufactures confidence. This skill defines what makes a test honest and how an agent proves it, so results are auditable and verifiable by someone who did not write the code. Auditability (traceability, retained reports, coverage and release evidence) is owned by `test-evidence`.

Industry basis: a test needs an independent oracle (ISTQB, ISO/IEC/IEEE 29119-1 concepts); coverage measures what ran, not what was verified, and mutation testing is widely regarded as the strongest check of test effectiveness (used at scale at Google); coverage targets are a team decision, not a universal mandate. See `.agents/skills/test-evidence/standards-map.md`.

## Applies When

Writing or changing a test, fixture, snapshot, mock or test helper; fixing a failing test; skipping, disabling or deleting a test; touching test runner, coverage or CI test configuration; reporting test results.

## Controls

| ID | Rule | Sev |
|---|---|---|
| TST-01.1 | Every test asserts an observable outcome of the behavior under test (return value, state change, emitted output, error); a test with no meaningful assertion is a defect | C |
| TST-01.2 | No tautological or self-referential assertions: constants against themselves, a value against itself, or an expected value computed by the production code or a copy of it; expected values come from the specification, an independent calculation, a published vector or a reviewed fixture | C |
| TST-01.3 | Every new or changed behavior test is proven fail-to-pass: it fails without the production change and passes with it, with both runs recorded (`red-green.sh`) | C |
| TST-01.4 | A bug-fix test reproduces the bug first (fails on the old code) and names the defect id; the fix then makes it pass | H |
| TST-01.5 | A failing test is never made green by weakening it: no deleted or loosened assertions, expected values copied from the new output, widened matchers, added skips, retries or try/catch, unless the specification changed and the change cites it | C |
| TST-01.6 | No skipped, disabled, focused (`only`) or expected-failure tests without a tracked reason, owner and expiry; the skip count is reported and never grows silently | H |
| TST-01.7 | Test doubles replace only boundaries that are slow, non-deterministic or not owned (network, clock, randomness, third-party services); the unit under test and its same-module collaborators are never mocked; fakes are preferred over interaction mocks | H |
| TST-01.8 | Interaction assertions (calls, arguments) accompany outcome assertions and never replace them, unless the interaction is itself the behavior; a test whose only assertions are on mocks it configured is rejected | H |
| TST-01.9 | Snapshot and golden-file updates are reviewed line by line with a stated reason; snapshots are small, intentional and never the only check of logic; auto-update flags are not used in CI | H |
| TST-01.10 | Production code contains no branches that detect test execution or special-case test inputs to make tests pass | C |
| TST-01.11 | Asynchronous tests await completion (promises awaited or returned, assertion counts guard callbacks); no assertion sits in a path that may never run (conditionals, swallowed exceptions, unawaited promises) | H |
| TST-01.12 | Test names state behavior and condition, one behavior per test, and never claim more than the assertions prove | M |
| TST-01.13 | Critical logic is checked by mutation testing on the changed code with a recorded break threshold; survivors become new tests or documented equivalent mutants; for any new test an agent also performs a manual single-fault check | H |
| TST-01.14 | Property-based or boundary-driven tests cover input spaces where examples are insufficient (parsers, calculations, serialization, state machines); seeds are logged so failures reproduce | M |
| TST-01.15 | Reported test status is only what was observed in this session: counts, duration and exit code come from the runner's own output; reports are never written or edited by hand; "not run" is stated when not run | C |
| TST-01.16 | Test configuration is not weakened to obtain green: discovery patterns, ignore lists, `passWithNoTests`, `continue-on-error`, shell fallbacks that force success, retries, thresholds and coverage excludes change only with a recorded decision; a run that executes zero tests fails | C |

Skill index:

| Skill | Owns |
|---|---|
| `test-evidence` | traceability, test design records, machine-readable reports, reproducibility, CI as system of record, coverage and mutation policy, flaky registry, test data, release acceptance records |

## Detection

- `bash .agents/audit/scan.sh tests` finds focused and skipped tests, tautologies, tests without assertions or with only weak ones, mock-only files, unawaited promise assertions, swallowed errors, fixed sleeps, test-aware production code, low thresholds, discovery weakening, and CI steps forced to pass.
- `bash .agents/audit/red-green.sh --cmd "<test command>"` proves fail-to-pass for the current change set.
- Review the diff of tests as carefully as production code: every changed expected value must trace to the specification.

## Fix Recipes

Fail-to-pass proof. With the change set in the working tree (tests plus production changes), run the project's test command through the tool: it reverts the production changes while keeping the tests, expects failure, restores them (verified byte for byte) and expects success. Read the red output: the failure should be an assertion about the new behavior, not only an import error. If the tool reports that the tests pass without the change, they are vacuous or test something else: rewrite them.

Manual single-fault check, for tests of existing behavior (no production change to revert):

1. Pick the line the test claims to protect.
2. Break it temporarily: flip an operator or boundary, return a constant, drop a call, swap an argument.
3. Run the test: it must fail on an assertion about that behavior.
4. Restore the file (`git checkout -- <file>`); never leave mutated code.
5. Record the fault and the failing assertion in the change report.

Oracle independence. Derive expected values from the acceptance criteria, hand-worked examples, published test vectors, a reference implementation or invariants (property tests, metamorphic relations). If a test needs production logic to compute its expected value, the test is checking the code against itself.

When a test fails after a change, decide which case applies and say so in the commit:

| Case | Action |
|---|---|
| Production bug | Fix the code; keep the test |
| Specification changed | Update the test and cite the specification change |
| The test was wrong | Fix it, and show that it now fails for the right reason (red-green or single-fault check) |
| "Make it pass" | Not allowed |

Doubles. Prefer in-memory fakes and real adapters in disposable environments over interaction mocks; mock at the boundary only; keep fakes honest with contract tests.

Mutation testing on the diff (examples; choose the project's tool): Stryker (`npx stryker run --incremental`, `thresholds.break`), Infection for PHP (`--git-diff-filter=AM --min-msi=...`), mutmut for Python, PIT for the JVM (`scmMutationCoverage`), cargo-mutants (`--in-diff`), gremlins for Go. Start with a break threshold the team can meet on new code and raise it for critical modules (auth, payments, money, data integrity, security controls).

Async tests: `await expect(promise).resolves...`, `return` the promise, or declare the expected assertion count; never assert inside a `catch` that may not execute.

Agent reporting block for every task that touches tests:

```text
Command: <exact command>   Exit code: <n>   Duration: <s>
Passed: <n>  Failed: <n>  Skipped: <n>  (from runner output)
Fail-to-pass: <red-green.sh verdict or single-fault check per test>
Changed tests: <paths>   Skipped or weakened: none | <list with reason and spec reference>
Not run: <what and why>
```

## Verification

- `scan.sh tests` shows no HIGH findings in changed files, or each is justified in the report.
- `red-green.sh` returns PASS for the change set; manual single-fault checks are recorded for tests of existing behavior.
- A second person (or a fresh agent session) can rerun the documented command and obtain the same counts.
- Mutation survivors on critical modules are triaged.

## Anti-Patterns & Traps

- Green-by-editing: changing expected values or matchers until the run passes.
- Mock theater: the unit under test and its collaborators mocked, asserting the mocks.
- Self-fulfilling oracle: the test recomputes the answer with the same formula as the code.
- Coverage theater: lines executed without assertions; `ignore` markers added to hit a number.
- Snapshot rubber stamp: regenerating snapshots without reading the diff.
- Test-aware production code: `if (test) return fixture`.
- Retry-until-green and zero-test passes: `--passWithNoTests`, narrowed `testMatch`, `|| true`.
- Declaring "all tests pass" without a runner output from this session.

## Remediation Prompt

`prompts/remediation/32-test-integrity.md` and `prompts/remediation/33-test-evidence.md`
