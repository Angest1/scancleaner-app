---
name: performance-benchmarking
description: Build reproducible benchmarks with recorded baselines, budgets, synthetic fixtures and honest reporting, and run them locally and in CI. Read when adding a benchmark harness, setting a performance target, claiming a speedup, or protecting a performance-critical path from regressions.
---

# Performance Benchmarking Skill

## Purpose & Scope

Turn performance from an impression into a repeatable measurement. `.agents/skills/performance-review` finds and fixes bottlenecks; this skill builds the instrument that proves the result and keeps it from regressing. It applies to any language and to CPU, I/O, memory, startup, throughput, and interface smoothness.

## When to Use

- A requirement or a plan states a performance target.
- A change claims to be faster, smaller or smoother.
- A path is performance-critical and has no measurement guarding it.
- Results differ between machines, runs or privilege levels and nobody can explain why.

## Preconditions & Inputs

- The user-visible outcome to protect (time to interactive, rows per second, peak memory, dropped frames).
- Non-functional requirements and their source (`.agents/skills/requirements`).
- A release-configuration build that can be run on demand.
- Permission for anything that reads real user data; writing to real data is never needed.

## Discovery Phase

1. **Find existing measurements**: harnesses, scripts, CI steps, dashboards, numbers quoted in documents.
2. **Map the critical paths**: cold start, warm start, incremental update, peak load, shutdown, and the paths users wait for.
3. **List environment factors**: hardware class, operating system, file system, power mode, privilege, caches, background scanners, network, data size and shape.
4. **Locate the fallback paths**: an optimized path and its fallback are two different benchmarks.

## Workflow & Method

```mermaid
flowchart TD
    A["Outcome and budget"] --> B["Fixture: synthetic, seeded, sized"]
    B --> C["Baseline on unchanged code"]
    C --> D["Change"]
    D --> E["Re-measure in the same conditions"]
    E --> F{"Correct and within budget?"}
    F -- "yes" --> G["Record result, conditions, caveats"]
    F -- "no" --> D
    G --> H["Guard in CI with tolerance"]
```

1. **Define the metric before the code**: name, unit, how it is measured, statistic (median and a high percentile, or minimum for pure CPU work), budget, and tolerance.
2. **Record the baseline first**: on the unchanged revision, with the same harness. A speedup without a baseline is an anecdote.
3. **Use two kinds of run**:
   * *Synthetic*: seeded fixtures generated in a temporary directory, portable, safe, suitable for CI.
   * *Realistic*: read-only on representative data, opt-in, for local runs; anything destructive uses generated copies only.
4. **Control the conditions**: release build, fixed thread count where relevant, warm-up iterations, several repetitions, cold and warm cache reported separately, no debugger, stated privilege level.
5. **Verify the work**: assert the result of the measured operation (counts, checksums) so a benchmark cannot become fast by doing nothing.
6. **Measure what users feel**: perceived latency and total latency separately; interface smoothness as frame times and long tasks, not only an average frame rate; peak memory, not only final memory.
7. **Emit machine-readable output** plus a short human summary, with revision, configuration and environment.
8. **Guard**: in CI compare ratios against a baseline from the same runner class with a tolerance; make noisy metrics informative rather than blocking; block on structural budgets that are deterministic (allocations, payload size, number of queries, animated properties).

## Outputs & Artifacts

- A benchmark entry point with one documented command per mode.
- A results document: environment, baseline, result, change, budget, status, and notes for every unmet or environment-dependent target.
- A CI job that publishes the machine-readable result.

## Safe Actions & Guardrails

- Never run destructive benchmarks on real data, volumes, accounts or production services (`destructive-operations`, when installed).
- Clean up generated fixtures, including after a failure.
- Do not weaken a safety check to improve a number; report the cost of the check instead.
- Do not delete or rewrite an old baseline; add a dated one.
- Do not publish machine names, user names or private paths in results.

## Validation & Verification

- Two consecutive runs of the same revision agree within the stated tolerance.
- A deliberate slowdown or a disabled optimization is detected by the harness (fail-to-pass for benchmarks).
- The measured operation's result is asserted.
- The baseline and the result come from the same harness, configuration and environment.

## Failure Handling & Rollback

- **Noise larger than the effect**: increase repetitions, isolate the factor, or report "no measurable difference".
- **Target depends on the environment** (privilege, hardware, security software): report both conditions and mark the target as conditional, not met.
- **Regression found**: bisect with the harness, then fix or revert; widening the tolerance needs a recorded decision.

## Success Criteria

- Anyone can reproduce the number with one command and the recorded conditions.
- Every performance claim has a baseline, a result and a budget.
- Regressions of protected paths fail or are visible in CI.
- Unmet targets are stated as plainly as met ones.

## Anti-Patterns & Traps

- **Best-run reporting**: quoting the fastest of many runs without saying so.
- **Debug-build numbers** compared with release-build numbers.
- **Warm cache called cold**: the second run measures the cache.
- **Moving baseline**: re-recording the baseline after the change.
- **Benchmarking the fallback** and publishing it as the fast path, or the reverse.
- **Average frame rate** hiding a few very long frames.
- **Shared CI runners as a stopwatch**: absolute times there are not comparable between runs.

## Lightweight Variant

For one function or query: time it on the old and new revision with the same seeded input, at least five repetitions in a release configuration, assert equal results, and paste both medians and the conditions in the change description.
