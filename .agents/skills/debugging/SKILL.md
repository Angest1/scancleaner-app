---
name: debugging
description: Investigate errors, failing tests, crashes, memory leaks, and unexpected behavior using scientific hypothesis-driven root cause analysis. Read when diagnosing bugs or test failures.
---

# Scientific Debugging Skill

## Purpose & Scope

Systematically diagnose, isolate, and resolve bugs, runtime exceptions, regressions, and unintended system behaviors. This skill replaces guesswork with a disciplined, hypothesis-driven scientific method to pinpoint the true root cause and prevent recurrence.

## When to Use

- When an automated test fails during development or CI.
- When an application throws runtime exceptions, panics, or crashes.
- When unexpected data, incorrect computations, or race conditions occur.
- When diagnosing intermittent/flaky behavior or performance anomalies.

## Preconditions & Inputs

- Error message, stack trace, failing test report, or bug description.
- Access to project source code and native test/execution commands.
- Ability to reproduce or simulate the failure condition.

## Discovery Phase

1. **Capture Exact Error Evidence**: Collect full stack traces, log lines, HTTP status codes, exit codes, and environment details.
2. **Isolate the Minimal Reproduction (MRE)**: Identify the exact sequence of inputs, state conditions, or test commands that trigger the bug.
3. **Inspect Recent Changes**: Check recent git commits or file modifications (`git diff`, `git log -p`) to identify when the behavior was introduced.

## Workflow & Method

```mermaid
flowchart TD
    A["Failing Behavior / Error Report"] --> B["Create Minimal Reproducible Example (MRE)"]
    B --> C["Formulate Falsifiable Hypotheses"]
    C --> D["Gather Evidence & Test Hypotheses (Logs/Debuggers)"]
    D --> E["Identify Verified Root Cause"]
    E --> F["Author Failing Regression Test"]
    F --> G["Apply Minimal Targeted Fix"]
    G --> H["Verify Fix & Ensure Zero Regressions"]
```

1. **Reproduce First**:
   * Never attempt to fix a bug before reproducing it consistently.
   * Write an automated test that fails consistently under the buggy condition.
2. **Formulate Falsifiable Hypotheses**:
   * State explicit hypotheses: "The failure occurs because `X` receives null when `Y` times out".
   * Do not guess wildly; list 2-3 most probable hypotheses based on stack traces and data flow.
3. **Test Hypotheses Systematically**:
   * Add non-destructive loggers, assertions, or use debuggers to inspect variables at critical decision points.
   * Eliminate disproven hypotheses one by one.
4. **Identify the True Root Cause**:
   * Distinguish symptoms from root causes (e.g., a NullPointer / undefined error is a symptom; the missing fallback or race condition is the root cause).
   * Ask the "5 Whys" to understand how the system reached the invalid state.
5. **Implement the Targeted Fix**:
   * Fix the root cause at the correct architectural layer.
   * Do not patch symptoms with defensive null checks if the underlying contract was violated.
6. **Lock in the Regression Test**:
   * Verify that the newly written regression test now passes.
   * Run the full test suite to ensure no collateral damage.

## Outputs & Artifacts

- **Automated Regression Test**: A dedicated test proving the bug was fixed and preventing future regressions.
- **Root Cause Summary**: A concise 3-part record:
  * `BUG:` Description of what failed.
  * `ROOT CAUSE:` Why it happened.
  * `FIX:` How it was resolved.

## Safe Actions & Guardrails

- **Never Blindly Suppress Errors**: Do not swallow exceptions with empty `catch` blocks or `try ... except: pass`.
- **Avoid "Shotgun Debugging"**: Never change random lines of code hoping the error goes away without understanding the mechanism.
- **Clean Up Instrumentation**: Remove all temporary debug logging, print statements, and instrumentation before committing.

## Validation & Verification

- Run the reproduction test: verify it was Red before the fix and is Green after the fix.
- Run the entire project test suite and static analysis to confirm zero side effects.

## Failure Handling & Rollback

- If the fix causes unexpected side effects or other tests to fail: revert the change immediately and re-evaluate the hypothesis.
- If the bug is unreproducible locally: investigate environment differences (configuration, database state, operating system, compiler flags).

## Success Criteria

- Bug is reliably reproduced with an automated test.
- Root cause is definitively identified and documented.
- Minimal fix resolves the issue completely.
- Zero regressions across the existing test suite.

## Anti-Patterns & Traps

- **Symptom Patching**: Adding `if (val == null) return;` instead of fixing why `val` became null in the first place.
- **Guess-and-Check**: Modifying multiple files simultaneously without verifying hypotheses.
- **Fixing Without a Test**: Closing a bug without writing a regression test to prevent recurrence.
- **Leaving Debug Clutter**: Committing temporary debug prints into production code.

## Lightweight Variant

For simple typos or obvious syntax errors:
- Inspect line from stack trace, fix the typo, re-run the specific test, verify green.
