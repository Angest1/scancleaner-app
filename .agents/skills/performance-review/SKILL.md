---
name: performance-review
description: Profile latency, diagnose memory leaks, optimize database queries, evaluate algorithmic complexity, and enforce performance budgets. Read when addressing performance, scaling, or resource bottlenecks.
---

# Performance Review & Optimization Skill

## Purpose & Scope

Evaluate, measure, and optimize software system performance, latency budgets, throughput, memory consumption, and algorithmic complexity. This skill enforces measurement-driven optimization rather than premature or speculative performance hacks.

For vague requests, new modules and large refactors of a web, SaaS or API project, read `reframe-app` first (when installed): it turns them into named techniques with budgets.
A new product starts from the presets in its lexicon (`#presets`). Its budgets are hypotheses until this skill measures them.

## When to Use

- When response times, query durations, or batch jobs exceed non-functional requirements.
- When diagnosing memory leaks, high CPU utilization, or unconstrained resource growth.
- When implementing data-heavy algorithms, sorting, graph traversal, or matrix operations.
- When reviewing database indexing, pagination, and caching strategies.

## Preconditions & Inputs

- Performance targets or non-functional requirements (from `.agents/skills/requirements`).
- System architecture and data flow diagrams (from `.agents/skills/architecture`).
- Baseline benchmarks or measurable reproduction scenarios.

## Discovery Phase

1. **Establish Measurable Baselines**: Measure current latency (P50, P95, P99), CPU utilization, memory footprint, and query execution times under realistic load.
2. **Identify Bottleneck Layer**: Pinpoint where time/resources are spent:
   * **Database / I/O**: Missing indexes, N+1 query loops, unpaginated scans, connection pool exhaustion.
   * **Network / Serialization**: Heavy payloads, excessive roundtrips, uncompressed assets.
   * **Compute / Algorithm**: `O(N^2)` or `O(2^N)` algorithms, excessive object allocation, locking/contention.
   * **Client / UI**: Unnecessary re-renders, layout thrashing, main thread blocking.

## Workflow & Method

```mermaid
flowchart TD
    A["Performance Issue / Target"] --> B["Profile & Measure Baseline (Never Guess)"]
    B --> C["Isolate Critical Hotpath & Bottleneck"]
    C --> D["Analyze Algorithmic Complexity (Time & Space)"]
    D --> E["Apply Targeted Optimization (Indexing, Caching, Algorithm)"]
    E --> F["Re-profile & Measure Delta Against Baseline"]
    F --> G["Ensure Correctness & Zero Behavioral Regressions"]
```

1. **Measure Before Optimizing**:
   * Use profilers, benchmark harnesses, and query analyzers (`EXPLAIN ANALYZE`, CPU profilers, memory flamegraphs).
   * Never refactor for performance based solely on intuition.
2. **Database & Query Optimization**:
   * Eliminate N+1 queries by batching or joining data.
   * Add targeted indexes for filtering, sorting, and foreign key columns.
   * Enforce mandatory pagination (`limit`/`offset` or cursor-based) on all collection endpoints.
3. **Algorithmic & Memory Optimization**:
   * Replace `O(N^2)` nested scans with `O(N)` hash lookups or `O(N log N)` operations where appropriate.
   * Stream large datasets rather than buffering gigabytes into memory.
   * Pool expensive objects or avoid unnecessary object cloning in hot loops.
4. **Caching & Asynchronous Decoupling**:
   * Apply cache-aside patterns with appropriate Time-To-Live (TTL) and eviction policies.
   * Ensure cache keys avoid collisions and do not leak cross-tenant data.
   * Offload heavy or non-blocking operations to background queues or worker pools.
5. **Enforce Performance Budgets**:
   * Set hard thresholds on payload sizes, bundle weights, and maximum computational limits.

## Outputs & Artifacts

- **Benchmark Report**: Comparative before-and-after metrics table demonstrating measurable improvement.
- **Optimized Code**: Clean, well-documented changes with explanatory comments on complex optimizations.

## Safe Actions & Guardrails

- **Correctness Over Speed**: Never sacrifice data integrity, domain invariants, or security checks for minor performance gains.
- **Do Not Invent Premature Caches**: Avoid introducing complex multi-layer caching before optimizing the underlying query or algorithm.
- **Document Non-Obvious Optimizations**: If a complex algorithm is chosen for performance, document its time/space complexity and trade-offs clearly.

## Validation & Verification

- Re-run benchmarks and confirm improvement against baseline under identical test conditions.
- Execute the full automated test suite to ensure no functional regressions were introduced.

## Failure Handling & Rollback

- If an optimization introduces race conditions, memory leaks, or stale cache anomalies: revert immediately and re-architect with simpler synchronization primitives.

## Success Criteria

- Measurable, statistically significant improvement in target metric (e.g., 50% latency reduction, 80% memory reduction).
- Full functional correctness and test suite passing cleanly.
- Algorithmic complexity documented and justified.

## Anti-Patterns & Traps

- **Premature Optimization**: Obfuscating simple readable code for negligible microseconds gains.
- **Unbounded Queries**: Querying `SELECT * FROM table` without limits or pagination.
- **Cache Without Invalidation**: Adding caches without a solid invalidation and TTL strategy.
- **N+1 Loops**: Executing a database query or network request inside a loop over collection items.

## Lightweight Variant

For small query or loop optimizations:
- Replace loop with map/dictionary lookup or add single missing index, verify test passes.
