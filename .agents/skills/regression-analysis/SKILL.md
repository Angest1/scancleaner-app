---
name: regression-analysis
description: Analyze backward compatibility, detect breaking changes in APIs and database schemas, verify contract invariants, and ensure safe data migrations. Read before modifying shared code or public interfaces.
---

# Regression Analysis & Compatibility Skill

## Purpose & Scope

Safeguard system stability by detecting, preventing, and mitigating regressions. This skill guides the rigorous evaluation of backward compatibility, API contract evolution, database schema migrations, and behavioral invariants when altering shared code.

## When to Use

- When modifying public API contracts, DTOs, or serialization formats.
- When applying database schema migrations or altering column types/constraints.
- When refactoring core domain algorithms or shared utility packages.
- When deprecating old features or updating major runtime dependencies.

## Preconditions & Inputs

- Existing technical specification (`SPEC.md`) and contract definitions.
- Proposed diff or planned changes.
- Existing database migration history and baseline schema.

## Discovery Phase

1. **Map Upstream & Downstream Consumers**: Identify all internal modules, mobile clients, web clients, microservices, or external third-party integrations consuming the modified interface.
2. **Review Historical Invariants**: Inspect existing tests and documentation to discover implicit contracts or invariants that existing callers rely upon.
3. **Inspect Active Database Migrations**: Verify previous migration scripts to ensure migration order and rollbacks are supported.

## Workflow & Method

```mermaid
flowchart TD
    A["Proposed Change to Shared Interface/Schema"] --> B["Identify All Consumer Dependencies"]
    B --> C["Classify Change (Additive, Deprecating, or Breaking)"]
    C --> D["Apply Expand and Contract Pattern"]
    D --> E["Design Backward-Compatible Data Migration"]
    E --> F["Execute Contract & Integration Regression Suite"]
    F --> G["Verify Zero Breakage for Existing Callers"]
```

1. **Classify Contract Changes**:
   * **Additive (Non-breaking)**: Adding optional fields, new endpoints, or new methods with default behavior.
   * **Deprecating (Non-breaking)**: Marking old fields/methods as deprecated while continuing to support them with warnings.
   * **Breaking (Destructive)**: Removing fields/methods, changing data types, making optional fields required, or altering error codes.
2. **Apply the "Expand and Contract" (Parallel Run) Pattern**:
   * *Phase 1 (Expand)*: Add the new schema/endpoint alongside the old one. Support both simultaneously.
   * *Phase 2 (Migrate)*: Update consumers to use the new schema/endpoint.
   * *Phase 3 (Contract)*: Safely remove the deprecated schema/endpoint only after all consumers have migrated.
3. **Database Migration Safety**:
   * Ensure migrations are non-locking and forward-compatible.
   * Never drop columns or rename columns in a single step in production environments.
   * Add new nullable/defaulted columns first, backfill data asynchronously, then apply non-null constraints.
4. **Author Comprehensive Regression Tests**:
   * Test legacy inputs against the updated system to verify backward compatibility.
   * Test error states to confirm status codes and error shapes remain consistent.

## Outputs & Artifacts

- **Compatibility Matrix**: Document of supported versions, deprecated fields, and transition timelines.
- **Migration & Rollback Scripts**: Forward-only, idempotent migration scripts.
- **Regression Test Suite**: Automated tests validating existing contracts.

## Safe Actions & Guardrails

- **Never Rename Columns/Fields Directly**: Use aliasing or multi-phase migration steps to prevent downtime.
- **Do Not Break Error Shapes**: Keep error response formats stable so client error handlers do not crash.
- **Never Perform Destructive Production Resets**: Always use forward-only migrations.

## Validation & Verification

- Run old integration tests or contract tests against the updated system.
- Test migrations in both directions (Up and Down / Forward and Rollback) against representative test data.

## Failure Handling & Rollback

- If a breaking regression is detected in staging or CI: revert the change immediately, re-introduce the legacy adapter, and reformulate as a phased migration.

## Success Criteria

- Zero downtime or broken callers during rollout.
- Full backward compatibility maintained for all active API versions.
- Schema migrations execute idempotently without locking critical tables.

## Anti-Patterns & Traps

- **Sudden Breaking Changes**: Changing API response types without versioning or deprecation notices.
- **Destructive Migrations**: Dropping columns while application code is still querying them.
- **Assuming Internal Callers Only**: Forgetting mobile apps or external integrations that cannot be updated instantly.
- **Skipping Regression Suites**: Assuming a change is safe because unit tests on the new logic pass.

## Lightweight Variant

For internal non-public function refactors:
- Search all references across workspace (`grep` / symbol search), update all callers in the same commit, run test suite.
