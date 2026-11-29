# System Architecture: [System / Project Name]

> **Specification-Driven Development (SDD) — System Architecture Definition**

## 1. Architectural Vision & Topology

Describe high-level architecture style (e.g., Clean Architecture, Modular Monolith, Hexagonal / Ports & Adapters, Microservices, Event-Driven).

- **Architecture Profile**: `[one profile per deployable unit, from .agents/skills/architecture/profiles.md]`
- **Boundary to Guard**: `[the profile's key boundary, stated for this system]`

The diagram and the tables in sections 2 and 3 show the layered reference case. Replace them with this system's real units, locations, and flow.

```text
[ Presentation / Interface Layer ]  (REST API / CLI / Web SPA / Mobile App)
                │
                ▼
[ Application Layer ]              (Use Cases / Workflow Coordinators / DTOs)
                │
                ▼
[ Domain Layer ]                   (Entities / Value Objects / Business Invariants)
                ▲
                │ (Implements Ports)
[ Infrastructure Layer ]           (Database Adapters / Cache / External APIs)
```

---

## 2. Layer Definitions & Responsibilities

| Layer | Code Location | Primary Responsibility | Dependency Rules |
|---|---|---|---|
| **Presentation** | `[e.g., src/presentation/]` | Handles HTTP/CLI requests, validates schema, serializes responses. | Depends on Application. Has no direct DB access. |
| **Application** | `[e.g., src/application/]` | Implements business use cases, coordinates transactions, invokes ports. | Depends on Domain and Ports. Framework agnostic. |
| **Domain** | `[e.g., src/domain/]` | Houses core business logic, entities, pure calculations, invariants. | Zero dependencies. Pure language constructs. |
| **Infrastructure** | `[e.g., src/infrastructure/]` | Implements storage, DB queries, message queues, third-party adapters. | Implements Application/Domain Ports. |

---

## 3. Component & Data Flow

Trace the typical end-to-end request lifecycle:

```mermaid
sequenceDiagram
    autonumber
    actor Client as Client / User
    participant Pres as Presentation (Controller)
    participant App as Application (Service)
    participant Dom as Domain (Entity)
    participant Infra as Infrastructure (Repository)
    participant DB as Database / External API

    Client->>Pres: HTTP / Command Request
    Pres->>Pres: Validate Input Bounds (Schema)
    Pres->>App: Execute Use Case (Command DTO)
    App->>Infra: Fetch Entity State (via Port)
    Infra->>DB: Query Persistent Storage
    DB-->>Infra: Raw Record
    Infra-->>App: Domain Entity
    App->>Dom: Invoke Business Mutation / Method
    Dom->>Dom: Verify Domain Invariants
    Dom-->>App: Mutated State / Event
    App->>Infra: Persist Mutated State
    Infra->>DB: Write Transaction (Scoped)
    DB-->>Infra: Commit Success
    Infra-->>App: Success
    App-->>Pres: Result DTO
    Pres-->>Client: Structured Response (HTTP 200/201)
```

---

## 4. Single Sources of Truth (SSOT)

| Concern / Business Rule | Authoritative File / Symbol | Consumed By |
|---|---|---|
| **Entity Schemas & Types** | `[e.g., src/domain/entities.ts / domain/models.rs]` | Application, Presentation, Tests |
| **Validation Rules & Caps** | `[e.g., src/domain/validation.ts / domain/rules.py]` | Controllers, Services, Client DTOs |
| **Configuration & Secrets** | `[e.g., src/config/env.ts / config/settings.py]` | Infrastructure, Server Entrypoint |
| **Error Catalog & Codes** | `[e.g., src/domain/errors.ts / domain/errors.go]` | Error Middlewares, Clients, Docs |

---

## 5. Structural Decisions & Known Traps

- **Decision 1: [e.g., Port & Adapter Isolation]**
  - *Rationale*: Allows swapping mock database during unit tests without spinning up real database engines.
  - *Trap*: Never import concrete database repository classes directly into application service constructors; inject interfaces.
- **Decision 2: [e.g., Tenant Scoping & Isolation]**
  - *Rationale*: Multi-tenant security requires strict isolation at query level.
  - *Trap*: Every database query must explicitly filter by `tenant_id`; never perform unscoped global lookups.
