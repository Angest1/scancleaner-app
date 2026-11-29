---
name: testing
description: Design and implement automated testing suites across unit, integration, end-to-end, property-based, and contract testing. Read when authoring tests, fixtures, or verifying test coverage; always read `test-integrity` too, which defines what makes a test honest.
---

# Automated Testing Strategy Skill

## Purpose & Scope

Establish comprehensive, reliable, and maintainable automated test suites that validate system behavior against specifications. This skill guides the design and implementation of tests across the testing pyramid—unit, integration, end-to-end (E2E), contract, and property-based testing.

## When to Use

- When implementing new features or domain logic.
- When creating automated regression suites for bug fixes.
- When designing mock fixtures, test doubles, or in-memory test databases.
- When assessing test coverage, edge-case resilience, or refactoring safety.

## Preconditions & Inputs

- Requirements and acceptance criteria (from `.agents/skills/requirements`).
- Technical specifications and domain contracts (from `.agents/skills/specification`).
- Native test runner and commands discovered (from `.agents/skills/project-discovery`).

## Discovery Phase

1. **Detect Test Framework & Utilities**: Identify the project's testing libraries (e.g., `pytest`, `cargo test`, `jest`, `vitest`, `go test`, `JUnit`, `xUnit`, `Mocha`).
2. **Inspect Existing Test Patterns**: Review existing test structure (naming conventions like `*.test.*`, `*.spec.*`, `test_*`, fixture helpers, mocking patterns, assertion styles).
3. **Check Test Configuration**: Inspect timeouts, test environments, setup/teardown hooks, and coverage reporting settings.

## Workflow & Method

```mermaid
flowchart TD
    A["Specification & Acceptance Criteria"] --> B["Select Testing Layer (Unit / Integration / E2E)"]
    B --> C["Design Test Cases (Happy Path, Boundary, Error)"]
    C --> D["Structure Test using AAA Pattern (Arrange, Act, Assert)"]
    D --> E["Implement Test Fixtures & Doubles (Mocks/Stubs/Fakes)"]
    E --> F["Execute Tests in Foreground & Inspect Results"]
    F --> G["Verify Test Isolation & Determinism (No Flakiness)"]
```

1. **Apply the Testing Pyramid**:
   * **Unit Tests (Base / Highest Volume)**: Test pure functions, domain calculations, entity invariants, and state machines in isolation. Fast, deterministic, no network/database I/O.
   * **Integration Tests (Middle Layer)**: Test interaction between multiple components (e.g., Application service + Repository with in-memory/test database, HTTP router + controllers).
   * **End-to-End (E2E) / System Tests (Top Layer / Focused)**: Test critical user journeys and full system workflows across real boundaries.
   * **Contract & Schema Tests**: Validate that serialized payloads match formal API schemas and database contracts.
2. **Follow the AAA (Arrange, Act, Assert) Pattern**:
   * **Arrange**: Set up prerequisites, test data, and inputs cleanly.
   * **Act**: Execute the single action or method under test.
   * **Assert**: Verify expected outcomes, return values, state changes, or error codes with clear failure messages.
3. **Cover Edge Cases & Boundary Conditions**:
   * Valid inputs (happy path).
   * Boundary values (0, 1, max allowed values, empty strings, empty arrays).
   * Invalid inputs (malformed types, out-of-range numbers, unhandled characters).
   * Failure modes (timeouts, network errors, unauthorized access, disk errors).
4. **Ensure Determinism & Isolation**:
   * Tests must be completely independent; execution order must not matter.
   * Clean up all state, test files, or database rows created during test execution.
   * Avoid hardcoded `sleep` calls; use polling with timeouts or event-driven waiters.

## Outputs & Artifacts

- **Automated Test Files**: Well-structured tests adhering to project conventions.
- **Reusable Test Helpers & Fixtures**: Shared test factories and doubles.
- **Test Execution Evidence**: Raw test runner outputs confirming green status.

## Safe Actions & Guardrails

- **Do Not Mock What You Do Not Own**: Avoid over-mocking complex external SDKs; test against clean interface boundaries instead.
- **Mandatory Companions**: `.agents/skills/test-integrity/SKILL.md` (no vacuous, over-mocked or weakened tests; fail-to-pass proof) and `.agents/skills/test-evidence/SKILL.md` (traceability, reports, release evidence).
- **Never Disable Tests Silently**: Do not comment out, skip (`.skip`, `#[ignore]`), or delete failing tests without explicit rationale and user agreement.
- **Keep Tests Fast**: Unit tests should execute in milliseconds; keep slow external I/O out of unit test suites.

## Validation & Verification

- Run test suites using the project's native command in the foreground.
- Confirm test counts, assertions, and zero failures or warnings.
- Intentionally modify a line of business logic to confirm the test fails (mutation check); for a change set, prove fail-to-pass with `bash .agents/audit/red-green.sh --cmd "<test command>"`.

## Failure Handling & Rollback

- If tests are flaky or intermittent: isolate the non-deterministic dependency (e.g., race conditions, unmocked system clocks, unseeded random generators, shared state).
- If test execution hangs: check for unclosed database connections, dangling async handles, or infinite loops.

## Success Criteria

- 100% of new domain logic and acceptance criteria covered by automated tests.
- All tests pass consistently on multiple consecutive runs.
- Test suites provide fast feedback and pinpoint failures with clear assertion messages.

## Anti-Patterns & Traps

- **Assertion-Free Tests**: Running code without asserting outputs or state transitions.
- **Test Interdependence**: Test B failing because Test A did not run first.
- **Mocking the World**: Mocking every collaborator so thoroughly that the test tests nothing real.
- **Slow Test Suites**: Introducing multi-second sleeps in unit tests.

## Lightweight Variant

For small single-function additions:
- Write 3 unit tests in the existing test file: Happy path, empty/boundary input, error input.
