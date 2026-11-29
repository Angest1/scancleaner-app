---
name: planning
description: Create phased implementation plans, dependency-ordered milestones, risk assessments, atomic tasks, and rollback strategies before writing code. Read before executing complex or multi-step tasks.
---

# Implementation Planning Skill

## Purpose & Scope

Structure the execution of software engineering tasks into ordered, atomic, verifiable steps. This skill ensures that complex features, refactors, and migrations are decomposed into low-risk phases with explicit risk assessments, testing gates, and rollback plans.

## When to Use

- Before starting implementation on any feature involving multiple files, modules, or services.
- When performing database schema migrations or breaking contract changes.
- When planning multi-stage refactorings or library upgrades.
- When collaborating with human reviewers or orchestrators requiring approval before execution.

## Preconditions & Inputs

- Technical specification (`SPEC.md` from `.agents/skills/specification`).
- Architecture definitions and ADRs (from `.agents/skills/architecture`).
- Project context and verification commands (from `.agents/skills/project-discovery`).

## Discovery Phase

1. **Map Impacted Files & Symbols**: List all existing files, functions, schemas, tests, and configurations that will be touched or created.
2. **Identify Dependency Ordering**: Determine which components must be created first (e.g., Domain models → Data access adapters → Application services → Controllers/UI → Tests).
3. **Assess Risks & Blast Radius**: Identify potential regressions, performance bottlenecks, breaking changes, or deployment risks.

## Workflow & Method

```mermaid
flowchart TD
    A["Specification & Architecture"] --> B["Identify Impacted Files & Contracts"]
    B --> C["Establish Dependency-Ordered Milestones"]
    C --> D["Decompose Milestones into Atomic Tasks"]
    D --> E["Formulate Per-Task Verification Criteria"]
    E --> F["Define Risk Mitigation & Rollback Strategy"]
    F --> G["Author Implementation Plan (PLAN.md)"]
```

1. **Phase Breakdown**: Group work into logical milestones:
   * **Phase 1: Domain & Contracts** (Core types, interfaces, schemas, pure functions).
   * **Phase 2: Infrastructure & Adapters** (Database queries, external clients, storage).
   * **Phase 3: Application & Presentation** (Use cases, controllers, UI views, CLI commands).
   * **Phase 4: Testing & Verification** (Unit tests, integration tests, E2E flows).
   * **Phase 5: Documentation & Skill Updates** (README, ADRs, skill sync).
2. **Atomic Task Specification**: For each task within a phase, define:
   * **Task Name & Target Files**.
   * **Action Description** (what is created, edited, or deleted).
   * **Verification Step** (exact command or test to verify the task).
3. **Risk Analysis & Mitigation**:
   * Itemize specific risks (e.g., "Data loss during migration", "API downtime", "Performance regression").
   * Define concrete mitigations for each risk.
4. **Rollback Strategy**:
   * Detail how changes can be safely reverted if verification fails (e.g., git revert, migration down scripts, feature flag toggles).

## Outputs & Artifacts

- **Implementation Plan Document**: Create or update `docs/plans/implementation-plan.md` or feature plan (using `templates/implementation-plan.md`).

## Safe Actions & Guardrails

- **Keep Tasks Atomic**: Each task should represent a small, cohesive modification that leaves the codebase in a compilable state.
- **Do Not Plan Mega-Steps**: Avoid steps like "Implement backend and frontend" — break them down into specific file-level changes.
- **Include Verification at Every Milestone**: Every phase must conclude with a verifiable test or check.

## Validation & Verification

- Review plan against acceptance criteria in `docs/requirements.md` and contracts in `SPEC.md`.
- Verify that dependency ordering has no circular cycles (Task A does not require Task B while Task B requires Task A).

## Failure Handling & Rollback

- If a plan is blocked during execution: stop at the current completed milestone, document the blocking issue, and formulate an updated sub-plan.
- Revert incomplete, broken changes to the last known green commit before attempting alternative approaches.

## Success Criteria

- Complete, chronological roadmap of atomic implementation steps.
- Clear file targets and unambiguous verification commands for every step.
- Documented risk analysis and fail-safe rollback procedures.

## Anti-Patterns & Traps

- **Unordered Task Lists**: Listing tasks without considering dependency prerequisites.
- **Vague Steps**: Writing "Add tests" without specifying test scenarios or target files.
- **Skipping Rollback Planning**: Assuming changes will never fail or need reversal.
- **Overwhelming Scope**: Attempting to implement an entire multi-week project in a single monolithic plan.

## Lightweight Variant

For small single-phase tasks:
- Inline 3-5 bullet task list in the work scratchpad: Target file, modification, test command.
