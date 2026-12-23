---
name: architecture
description: Define system architecture, layer boundaries, dependency inversion, module structures, and Architecture Decision Records (ADRs). Read before adding modules, moving code across layers, or making structural decisions.
---

# System Architecture Skill

## Purpose & Scope

Guide the design, organization, and structural governance of software systems. This skill enforces strict separation of concerns, single sources of truth, dependency inversion, clean layer boundaries, and formal recording of architectural decisions.

For vague requests, new modules and large refactors of a web, SaaS or API project, read `reframe-app` first (when installed): it turns them into named techniques with budgets.
A new product starts from the presets in its lexicon (`#presets`). Record costly choices taken from it in an ADR.

## When to Use

- When structuring a greenfield application, library, microservice, or CLI tool.
- When creating new modules, packages, or major domain boundaries.
- When refactoring existing systems or relocating code across architectural layers.
- When making non-trivial structural or technology trade-offs that warrant an Architecture Decision Record (ADR).

## Preconditions & Inputs

- Project context (from `.agents/skills/project-discovery`).
- Technical specification (from `.agents/skills/specification`).
- Existing architecture documentation or current codebase layout.

## Discovery Phase

1. **Map Existing Architecture**: Inspect directory structure and dependency graphs. Identify where domain logic, application orchestration, presentation/controllers, and infrastructure adapters currently live.
2. **Identify Boundary Violations**: Check if presentation/UI layers directly access databases or third-party SDKs, or if domain models depend on infrastructure frameworks.
3. **Inspect Existing ADRs**: Read existing decision records in `docs/decisions/` or `docs/adr/` to understand past architectural choices and constraints.

## Workflow & Method

```mermaid
flowchart TD
    A["Specification & System Goals"] --> B["Define Bounded Contexts & Modules"]
    B --> C["Establish Layered Architecture & Dependency Inversion"]
    C --> D["Define Ports / Interfaces & Adapters"]
    D --> E["Formulate Data Flow & Request Lifecycle"]
    E --> F["Document Known Traps & Structural Constraints"]
    F --> G["Author Architecture Definition & ADRs"]
```

0. **Select the Architecture Profile**:
   * Identify the system's shape and pick the matching profile in `.agents/skills/architecture/profiles.md`. In an existing project, document the profile already in use; do not migrate it as a side effect of a task.
   * Apply the steps below through that profile: the four roles are responsibilities, and their concrete homes differ per profile.
1. **Establish Layer Separation (Clean / Hexagonal / Onion / Layered)**:
   * **Domain Layer**: Core entities, pure business calculations, state machines, domain events. No external dependencies.
   * **Application Layer**: Use cases, service coordinators, workflow orchestration, transaction boundaries.
   * **Presentation / Interface Layer**: REST/gRPC controllers, CLI commands, web/mobile UI views, event subscribers.
   * **Infrastructure Layer**: Database repositories, network clients, message brokers, file storage, third-party API adapters.
2. **Apply Dependency Inversion Principle (DIP)**:
   * High-level modules (Domain/Application) declare interfaces (Ports).
   * Low-level modules (Infrastructure) implement those interfaces (Adapters).
   * Dependencies point inward: Presentation → Application → Domain ← Infrastructure.
3. **Define Communication & Data Flow**:
   * Map the end-to-end request lifecycle: Input Parsing → Authorization → Application Service → Domain Invariant Check → Repository Persistence → Response Mapping.
4. **Author Architecture Decision Records (ADRs)**:
   * For any major choice (e.g., database selection, caching strategy, concurrency model, library adoption), record Context, Decision, Rationale, Consequences, and Alternatives Considered.
5. **Document Structural Invariants**:
   * Explicitly record "Known Traps" and rules for future maintainers (e.g., "The web client never calls third-party APIs directly", "All tenant queries must pass through a scoping context").

## Outputs & Artifacts

- **Architecture Documentation**: Create or update `docs/architecture.md` (using `templates/architecture.md`).
- **Architecture Decision Records**: Author ADR files in `docs/decisions/NNNN-<topic>.md` (using `templates/decision-record.md`).

## Safe Actions & Guardrails

- **Do Not Duplicate Domain Logic**: Ensure business rules exist in exactly one location.
- **Do Not Couple Domain to Frameworks**: Avoid importing web frameworks, ORM decorators, or platform-specific SDKs into the pure domain core when clean boundaries are required.
- **Do Not Force a Profile**: Never restructure a working system into layered or hexagonal form because it is this skill's reference case; use the profile the project has.
- **Do Not Introduce Circular Dependencies**: Ensure package/module import graphs remain Directed Acyclic Graphs (DAG).

## Validation & Verification

- Verify that dependencies only point in allowable directions (e.g., Domain does not import Infrastructure).
- Check that all interfaces required by application services have concrete adapter implementations.
- Verify module cohesion and loose coupling.

## Failure Handling & Rollback

- If an architectural boundary proves overly complex or causes excessive indirection: simplify to the simplest pragmatic layered model while preserving testability.
- If architectural refactoring breaks existing features: stage the transition using the Strangler Fig pattern or compatibility shims.

## Success Criteria

- Clear, documented system topology and component responsibilities.
- Loose coupling: components can be tested in isolation using mock/stub adapters.
- Single source of truth for business logic and data structures.
- All structural decisions are justified with recorded ADRs.

## Anti-Patterns & Traps

- **Spaghetti Architecture**: Mixing database queries, UI rendering, and business calculations in a single function or file.
- **Premature Over-Abstraction**: Creating dozens of interface layers for simple, non-varying operations.
- **Leaky Abstractions**: Exposing database-specific errors or types through application interfaces.
- **God Objects / God Services**: Concentrating entire application logic into massive monolithic classes or files.

## Lightweight Variant

For small projects or simple CLI tools:
- Standard 3-tier separation: Entrypoint / CLI → Core Logic / Domain → I/O / Storage Helpers.
- Document key decisions directly in the project README or brief notes.
