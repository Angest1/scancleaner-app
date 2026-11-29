# Architecture Profiles

> Reference for `.agents/skills/architecture/SKILL.md`. Maps the four universal roles (Presentation, Application, Domain, Infrastructure) onto common system shapes, so the dependency rule can be applied to the architecture a project actually has.

The roles are responsibilities, not folder names. A project complies when each responsibility has one identifiable home and dependencies point toward the business rules, whatever the directories are called.

## Selecting a Profile

1. **Existing project**: identify the profile already in use from the code and document it. Never migrate a working system to another profile as a side effect of a task; a migration is its own decision and requires an ADR.
2. **New project**: choose the simplest profile that satisfies the stated requirements. Record the choice and the rejected alternatives in an ADR.
3. **Composite systems**: a system may combine profiles (for example a monorepo holding a client application and a layered service). Assign one profile per deployable unit and define the contract between units.
4. **Record it**: write the selected profile in `project-context.md` and in the architecture section of the project `AGENTS.md`, replacing the generic diagram with the project's real one.

## Profiles

| Profile | Presentation | Application | Domain | Infrastructure | Boundary to guard |
|---|---|---|---|---|---|
| **Layered / Hexagonal service** | Controllers, handlers, resolvers | Use cases, transaction boundaries | Entities, invariants, pure rules | Repositories, clients, adapters behind ports | Domain imports nothing from frameworks or adapters |
| **Modular monolith** | One entry layer per module, or a shared one that only delegates | Each module's public interface | Private to each module | Private to each module, plus shared platform services | Modules interact only through public interfaces; no shared tables or internal imports across modules |
| **Distributed services** | Each service's API or consumer endpoints | Each service's use cases | Owned by exactly one service | Each service's own data store and clients | A service never reads another service's storage; contracts are versioned and tested |
| **Event-driven / messaging** | Message consumers, schedulers, API ingress | Handlers and process managers (sagas) | Aggregates and the events they emit | Broker, outbox, stores | Handlers are idempotent; event schemas are contracts; publish is atomic with the state change |
| **Client application (web, mobile, desktop)** | Views, components, navigation | State management, view models, flows | Client-side rules and validation shared with or derived from the server contract | API client, local storage, device and platform APIs | Views never call the network or storage directly; the server remains the authority for every rule it enforces |
| **CLI tool** | Argument parsing, output formatting, exit codes | Command implementations | Core logic as pure functions | File system, network, process and environment access | Core logic is callable without the CLI and performs no direct I/O |
| **Library / SDK** | The public API surface | Orchestration behind the public API | Core algorithms and types | Optional adapters supplied or injected by the caller | The public surface is the contract: semantic versioning, no leaked internal or third-party types |
| **Data pipeline / batch** | Job definitions, triggers, schedules | Stage orchestration and dependency graph | Transformations as pure functions over records | Sources, sinks, checkpoints | Stages are re-runnable without duplicating output; schemas between stages are explicit contracts |
| **Serverless functions** | The function handler (event parsing and response mapping only) | Use case invoked by the handler | Shared rules package | Managed service clients | Handlers stay thin; no business rules in the handler; no state kept between invocations |

## Cross-Cutting Rules (All Profiles)

- **One authority per rule**: a business rule, schema, or constant has exactly one definition. Other units import it, generate from it, or verify against it with a contract test.
- **Contracts at every boundary**: wherever two units meet (module, service, stage, client and server), the exchanged shape is specified and validated on the receiving side.
- **Inward dependencies**: code that changes for technical reasons depends on code that changes for business reasons, never the reverse.
- **Testability as the check**: if the domain role cannot be tested without starting a framework, a network, or a database, the boundary is in the wrong place.

## When No Profile Fits

Describe the system in terms of the four roles directly, state the dependency direction between its units, and record the result in the architecture document. Add the new profile here only if it is reusable across projects.
