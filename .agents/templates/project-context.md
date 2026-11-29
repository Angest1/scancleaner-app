# Project Context: [Project Name]

> **Living snapshot of the project stack, architecture, conventions, and verification tooling.**

## 1. Overview & Business Goal

- **Project Name**: [Project Name]
- **Repository Type**: [Monorepo / Polyrepo / Monolith / Microservices]
- **Primary Domain**: [e.g., E-commerce, Routing, Analytics, Financial Services, Developer Tool]
- **Key Objectives**: [Brief description of the primary user value and business goals]

---

## 2. Technology Stack & Runtime

| Component | Technology / Runtime | Version / Engine |
|---|---|---|
| **Primary Language(s)** | [e.g., Rust, TypeScript, Python, Go, Kotlin] | [e.g., Rust 1.80, Node 20, Python 3.12] |
| **Package / Dependency Manager** | [e.g., Cargo, pnpm, poetry, go modules, Gradle] | [e.g., pnpm 9.x, Cargo] |
| **Frameworks / Libraries** | [e.g., Express, FastAPI, Axum, React, Gin] | [e.g., FastAPI 0.110] |
| **Database & Persistence** | [e.g., PostgreSQL, SQLite, Redis, MongoDB] | [e.g., Postgres 16] |
| **ORM / Query Builder** | [e.g., Prisma, Diesel, SQLAlchemy, sqlx] | [e.g., sqlx 0.7] |
| **Infrastructure / Deployment** | [e.g., Docker, Kubernetes, AWS Lambda, Bare Metal] | [e.g., Docker Compose] |

---

## 3. Native Script & Verification Matrix

*These are the exact verified commands discovered for this repository:*

| Verification Step | Command | Purpose |
|---|---|---|
| **Format Check** | `[e.g., cargo fmt --check / pnpm format:check / black --check]` | Verify code formatting |
| **Lint / Static Analysis** | `[e.g., cargo clippy / pnpm lint / flake8 / golangci-lint]` | Detect code smells & bugs |
| **Type Check** | `[e.g., pnpm typecheck / mypy . / tsc --noEmit]` | Static type checking |
| **Unit Tests** | `[e.g., cargo test --lib / pnpm test:unit / pytest tests/unit]` | Fast isolated test suite |
| **Integration Tests** | `[e.g., cargo test --test integration / pytest tests/integration]` | Multi-component verification |
| **Build / Compile** | `[e.g., cargo build --release / pnpm build / go build]` | Production artifact build |
| **Security Audit** | `[e.g., cargo audit / pnpm audit / pip-audit]` | Vulnerability scanner |

---

## 4. Directory & Layer Layout

```text
[project-root]/
├── src/ / app/ / cmd/     # Primary source code entrypoints
├── tests/ / spec/         # Automated test suites
├── docs/                  # Architecture, ADRs, specifications
│   ├── decisions/         # Architecture Decision Records (ADRs)
│   └── specs/             # Technical specifications (SPEC.md)
├── .agents/skills/                # Living repository engineering skills
└── AGENTS.md              # Root operating guide for AI agents
```

---

## 5. Architectural Boundaries & Conventions

- **Architecture Profile**: `[e.g., Layered service / Modular monolith / Event-driven / Client application / CLI / Library; see .agents/skills/architecture/profiles.md]`
- **Domain Model Location**: `[e.g., src/domain/ or packages/core/]`
- **Application Services / Use Cases**: `[e.g., src/application/ or src/services/]`
- **Presentation / API Controllers**: `[e.g., src/presentation/ or src/api/]`
- **Infrastructure / Data Access**: `[e.g., src/infrastructure/ or src/db/]`
- **Error Handling Idiom**: `[e.g., Typed Domain Errors with centralized error middleware / Result<T, E>]`
- **Naming Conventions**: `[e.g., snake_case for Python/Rust, camelCase for TS/Go]`

---

## 6. Active Environment Variables & Configuration

| Variable Name | Required? | Purpose / Description | Example Value |
|---|---|---|---|
| `DATABASE_URL` | Yes | Database connection string | `postgres://user:pass@localhost:5432/db` |
| `PORT` | No | Application HTTP listening port | `8080` (default) |
| `LOG_LEVEL` | No | Logging verbosity | `info` |

---

## 7. Known Traps & Non-Negotiable Invariants

- *Invariant 1*: [e.g., Never query the database directly from UI or presentation controllers.]
- *Invariant 2*: [e.g., All mutations must be wrapped in a database transaction with tenant scoping.]
- *Invariant 3*: [e.g., External provider errors must be caught and mapped to domain error types.]
