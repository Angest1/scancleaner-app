---
name: reframe-app
description: Turn vague web, SaaS, PWA or API requests ("it feels slow", "the dashboard is overwhelming", "it hangs under load", "data gets overwritten") into exact techniques with measurable budgets before coding. Read on /reframe-app, a new project, view, module or critical endpoint, or before a UI or architecture refactor.
---

# Reframe App

## Purpose & Scope

Precise vocabulary is executable. Produce a measurable spec, on any stack, before code. Guardrail skills keep their controls; games use `reframe-game`.

## When to Use

- `/reframe-app`, or vague feedback on UX, perceived speed, clutter, inconsistent state, concurrency, resilience or migrations.
- New project, view, module or critical endpoint; large refactor.

Skip it for copy, colour or spacing tweaks, typos, specific syntax or type bugs and throwaway scripts.

## Preconditions & Inputs

The complaint in the user's words, product type, stack, real scale.

## Discovery Phase

Read the current flow and its limits. In `references/app-craft-lexicon.md`, search `{#anchor}` and read only that section. For Docker/Compose dev loops and low-noise builds, consult `references/docker-dev-loop.md`.

## Workflow & Method

1. **Pick anchors.** New project or large module: `#presets` first, then only what it needs.

| Problem | Anchor |
|---|---|
| Slow, janky, jumps | `#perceived-speed` |
| Cluttered, confusing | `#ux-clarity` |
| Hangs, outages, load | `#resilience` |
| Lost or duplicate writes | `#distributed-correctness` |
| Queries, APIs, tenants | `#data-api` |
| Blind spots, access, abuse | `#observability-security` |

2. **Select 5 to 8 techniques** by exact English name (fewer for one flow). Drop what the current scale does not need.
3. **Set budgets and contracts**: `INP < 200ms`, `timeoutMs = 5000`, `idempotencyKey = required`, `skeletonDelayMs = 150`, `cursorPaginationLimit = 50`, `p95LatencyTargetMs = 300`. Never adjectives.
4. **Gate correctness.** Check loading, empty, error and partial states; rollback of each optimistic change; empty arrays in permission checks (vacuously true); fail closed on security.

## Outputs & Artifacts

`Technique | Budget/Contract | Where it applies | Risk/Guardrail`, then the rewritten spec. If the user asked to implement, continue with it.

## Safe Actions & Guardrails

- Respect Read-Before-Write and existing contracts.
- Never show payments or permissions as done before the server confirms.

## Validation & Verification

Every row has a number or contract, a real file and a safeguard. Test the failure path, not only success.

## Failure Handling & Rollback

If a budget is missed, measure before adding techniques. If the cause is a bug, use `debugging`.

## Success Criteria

Another agent can build the spec without asking what "fast" or "clean" means.

## Anti-Patterns & Traps

Loading the whole lexicon, distributed patterns for one server, retries without idempotency, spinners over slow queries.

## Lightweight Variant

One flow: one anchor, 1 to 3 techniques, table only.
