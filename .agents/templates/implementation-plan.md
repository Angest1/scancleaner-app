# Implementation Plan: [Feature / Milestone Name]

> **Specification-Driven Development (SDD) — Implementation Plan Phase**  
> **Linked Specification**: [`docs/specs/SPEC.md`](#)  
> **Linked Architecture**: [`docs/architecture.md`](#)  
> **Status**: [Proposed / Approved / In Progress / Completed]

---

## 1. Plan Overview & Execution Strategy

Brief summary of the implementation strategy. State the order of milestone execution, architectural layering approach, and primary verification checkpoints.

---

## 2. Impacted Files & Components Matrix

| Action | File Path | Component / Layer | Description of Changes |
|---|---|---|---|
| `Create` | `[e.g., src/domain/models.ts]` | Domain | Author new domain models, value objects, invariants |
| `Create` | `[e.g., src/application/use-case.ts]` | Application | Implement application use-case orchestration |
| `Modify` | `[e.g., src/infrastructure/repo.ts]` | Infrastructure | Add persistence query methods |
| `Modify` | `[e.g., src/presentation/routes.ts]` | Presentation | Register HTTP route and controller handler |
| `Create` | `[e.g., tests/unit/use-case.spec.ts]` | Tests | Author unit and integration tests |
| `Modify` | `[e.g., docs/architecture.md]` | Documentation | Update documentation and skill rules |

---

## 3. Dependency-Ordered Milestones & Atomic Tasks

### Milestone 1: Core Domain Entities & Contract Definitions
- [ ] **Task 1.1: Define Domain Types & Interfaces**
  - *Files*: `src/domain/types.ts`
  - *Action*: Add entity definitions, bounded types, and error classes.
  - *Verification*: `[e.g., pnpm typecheck / cargo check / mypy]`
- [ ] **Task 1.2: Author Pure Domain Calculation & Unit Tests**
  - *Files*: `src/domain/calculator.ts`, `tests/unit/calculator.spec.ts`
  - *Action*: Implement pure calculation logic; write unit test suite.
  - *Verification*: `[e.g., pnpm test / cargo test / pytest]`

### Milestone 2: Infrastructure Adapters & Data Persistence
- [ ] **Task 2.1: Implement Repository Port Adapter**
  - *Files*: `src/infrastructure/database_repo.ts`
  - *Action*: Implement database query execution with tenant scoping.
  - *Verification*: `[e.g., pnpm test:integration / cargo test --test db]`

### Milestone 3: Application Services & Presentation Endpoints
- [ ] **Task 3.1: Implement Application Orchestration Service**
  - *Files*: `src/application/service.ts`
  - *Action*: Coordinate domain logic, repository persistence, and events.
  - *Verification*: `[e.g., pnpm test tests/unit/service.spec.ts]`
- [ ] **Task 3.2: Expose Endpoint & Controller with Validation**
  - *Files*: `src/presentation/controller.ts`, `src/presentation/routes.ts`
  - *Action*: Bind input schema validator, authorization guard, and error mapping.
  - *Verification*: `[e.g., pnpm test:e2e / pytest tests/e2e]`

### Milestone 4: Full Verification, Documentation & Skill Sync
- [ ] **Task 4.1: Run End-to-End Verification Pipeline**
  - *Action*: Execute `format → lint → typecheck → test → build`.
  - *Verification*: Verify 100% green exit code.
- [ ] **Task 4.2: Synchronize Documentation & Skills**
  - *Files*: `docs/architecture.md`, `.agents/skills/<name>/SKILL.md`
  - *Action*: Update living docs to reflect new contracts and invariants.

---

## 4. Risk Analysis & Mitigation

| Identified Risk | Severity | Blast Radius | Mitigation Strategy |
|---|---|---|---|
| **Risk 1: Database Migration Lock** | High | Production DB | Use non-blocking additive migration with nullable columns. |
| **Risk 2: Breaking API Changes** | Medium | Client consumers | Support legacy payload fields simultaneously during transition. |
| **Risk 3: Performance Degradation** | Medium | High-traffic endpoint | Add index on `(tenant_id, created_at)` and enforce pagination limit. |

---

## 5. Rollback Strategy

1. **Code Rollback**: `git revert <commit-hash>` to restore previous working state cleanly.
2. **Database Rollback**: Execute corresponding `down` migration script or reverse migration step.
3. **Configuration Rollback**: Revert environment variable changes or disable feature flag `FEATURE_X=false`.
