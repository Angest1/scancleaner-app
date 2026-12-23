---
name: specification
description: Define formal technical specifications, data contracts, API schemas, state machines, domain models, and error invariants. Read before implementing non-trivial modules or contracts.
---

# Technical Specification Skill (SDD)

## Purpose & Scope

Author rigorous, unambiguous technical specifications that serve as the single source of truth for software behavior. This skill is the core pillar of Specification-Driven Development (SDD), bridging requirements into precise contracts, schemas, domain invariants, and interfaces before implementation starts.

## When to Use

- When building a new system, library, service, or feature module from scratch.
- When introducing or altering public APIs, RPC endpoints, or CLI interfaces.
- When creating or modifying data models, database schemas, or serialized event payloads.
- When defining complex state machines, workflow lifecycles, or domain validation rules.

## Preconditions & Inputs

- Accepted requirements and acceptance criteria (from `.agents/skills/requirements`).
- Project context and technology constraints (from `.agents/skills/project-discovery`).
- Existing domain models or schema definitions.

## Discovery Phase

1. **Inspect Existing Contracts**: Check existing schema files, IDLs (OpenAPI, Protobuf, GraphQL, JSON Schema), database schemas (migrations, ORM models), or domain entity classes.
2. **Identify Cross-Cutting Invariants**: Identify existing conventions for serialization (e.g., camelCase vs snake_case, UTC ISO-8601 timestamps, UUID format).
3. **Analyze Upstream & Downstream Dependencies**: Determine what systems or client consumers will consume the specified interfaces.

## Workflow & Method

```mermaid
flowchart TD
    A["Requirements & Scope"] --> B["Define Domain Entities & Data Models"]
    B --> C["Specify Public Interfaces & API Contracts"]
    C --> D["Model State Machines & Lifecycle Transitions"]
    D --> E["Formulate Error Catalog & Failure Semantics"]
    E --> F["Document Security, Validation & Performance Invariants"]
    F --> G["Author Specification Artifact (SPEC.md)"]
```

1. **Model Domain Entities**: Specify data structures, properties, primitive types, bounds (min/max lengths, regex formats), and nullability.
2. **Define Interface & API Contracts**:
   * Protocol / Transport (REST, GraphQL, gRPC, CLI flags, IPC).
   * Request / Input signatures and bounded validation schemas.
   * Response / Output payloads and status codes.
   * Idempotency requirements and header specifications.
3. **Map State Machines**:
   * Define all allowable states (e.g., `Draft`, `Pending`, `Active`, `Archived`, `Failed`).
   * Explicitly document valid transitions: `State_A → Event → State_B`.
   * Write the full transition table: one row per state and event, allowed or refused, including terminal states and what each state permits (edit, pay, send, delete). A blank cell is a question for the owner, not a default.
   * Name the exceptions explicitly (for example, an expired quote the customer accepted in time may still be approved) and which transitions are final.
   * Enforce fail-safe behavior for invalid transition attempts: the server refuses them, the interface hides or disables them and says what to do instead, and the acceptance criteria include a test for each refused transition (`hardening-baseline` SEC-00.5).
4. **Define Error Taxonomy**:
   * Classify client errors (4xx / bad input / domain rule violation) vs. system errors (5xx / infrastructure failure).
   * Standardize error response structure (e.g., `code`, `message`, `details`, `timestamp`).
   * Specify retry policies (e.g., exponential backoff, jitter, circuit breakers).
5. **Establish Domain Invariants**:
   * Non-negotiable rules (e.g., "An invoice total must equal the sum of line items minus discounts", "Account balance cannot drop below zero").

## Outputs & Artifacts

- **Technical Specification Document**: Author `SPEC.md` or feature-level specification using `templates/specification.md`.
- **Contract Schemas**: Schema definitions, DTOs, or interface stubs ready for implementation.

## Safe Actions & Guardrails

- **Single Source of Truth**: Ensure domain models and DTOs have one authoritative definition; avoid duplicating field definitions across inconsistent layers.
- **Fail-Closed Validation**: Specify that unvalidated or unexpected fields are either stripped or rejected.
- **Strict Typing**: Specify explicit types rather than generic dynamic objects (`any`, `object`, untyped dictionaries).

## Validation & Verification

- Review specification against all acceptance criteria in `docs/requirements.md`.
- Validate that all edge cases (null inputs, empty collections, maximum sizes, network timeouts, concurrent mutations) have specified handling.
- Verify that error responses do not leak sensitive infrastructure or credentials.

## Failure Handling & Rollback

- If a specification reveals conflicting domain constraints: pause and resolve the conflict before proceeding to architecture and implementation.
- If backward compatibility is broken: formulate a versioning or migration strategy (e.g., v1/v2 endpoints, additive schema changes).

## Success Criteria

- Complete, unambiguous description of data shapes, endpoints, state transitions, and error behaviors.
- Developers and agents can implement and test the feature entirely from the specification without guessing.
- All non-functional invariants are formally recorded.

## Anti-Patterns & Traps

- **Vague Interfaces**: Defining endpoints or methods with untyped payload parameters without schema constraints.
- **Undocumented Errors**: Leaving error conditions to "runtime discovery" instead of explicitly cataloging status codes and error codes.
- **States Without Transitions**: Listing the states of a record and leaving which changes are allowed to whoever implements it.
- **Hidden Invariants**: Relying on unwritten assumptions rather than formal invariants.
- **Premature Code Writing**: Writing business logic before agreeing on interface contracts.

## Lightweight Variant

For minor additions or bug fixes:
- Write a concise inline contract diff: Input schema, Output schema, and Error codes in the task plan.
