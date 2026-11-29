---
name: requirements
description: Analyze user requests, resolve ambiguities, define functional and non-functional requirements, user stories, and acceptance criteria. Read when starting a new project, feature, or major enhancement.
---

# Requirements Engineering Skill

## Purpose & Scope

Transform vague or high-level problem statements, user requests, and business objectives into clear, unambiguous, testable, and actionable requirements. This skill represents the second critical phase of the Specification-Driven Development (SDD) lifecycle.

## When to Use

- When receiving a new feature request or project brief.
- When existing requirements are ambiguous, contradictory, or underspecified.
- When scoping out Minimum Viable Products (MVPs) or greenfield systems.
- Before authoring technical specifications or architectural designs.

## Preconditions & Inputs

- Initial user request, problem statement, or business goal.
- Project context (discovered via `.agents/skills/project-discovery`).
- Existing system constraints, domain vocabulary, or product documentation.

## Discovery Phase

1. **Clarify Objectives & Stakeholders**: Identify who the user is, what problem is being solved, and what constitutes successful delivery.
2. **Identify System Boundaries**: Distinguish what is inside the scope of the current request versus what is deferred or explicitly out-of-scope.
3. **Discover Constraints**: Check for performance targets, security requirements, backward compatibility needs, licensing boundaries, and accessibility standards.

## Workflow & Method

```mermaid
flowchart TD
    A["User Request / Problem Brief"] --> B["Clarify Ambiguities & Edge Cases"]
    B --> C["Define Functional Requirements (FRs)"]
    C --> D["Define Non-Functional Requirements (NFRs)"]
    D --> E["Formulate User Stories & Scenarios"]
    E --> F["Establish Verifiable Acceptance Criteria (Gherkin/Checklist)"]
    F --> G["Review Scope with User / Stakeholders"]
```

1. **Extract Core Intent**: Break down the prompt into primary user objectives, background context, and expected outcomes.
2. **Formulate User Stories**: Use the standard format:
   * *As a* `<persona / actor>`, *I want to* `<perform action>`, *So that* `<achieve business value>`.
3. **Define Functional Requirements (FRs)**: Explicitly itemize capabilities, business rules, inputs, computations, and state transitions.
4. **Define Non-Functional Requirements (NFRs)**: Quantify targets for:
   * **Performance**: Response times, throughput, latency budgets.
   * **Security**: Authentication, authorization, privacy, data protection.
   * **Reliability**: Error tolerance, retry semantics, availability.
   * **Maintainability**: Test coverage, documentation, modularity.
5. **Establish Acceptance Criteria**: Formulate criteria using Given/When/Then (BDD format) or unambiguous checklists. Every criterion must be verifiable by automated or manual testing.
6. **Flag Out-of-Scope Items**: Explicitly list potential distractions or adjacent features that will not be addressed in this scope.

## Outputs & Artifacts

- **Requirements Document**: Create or update `docs/requirements.md` or a feature-specific requirements file (using `templates/requirements.md`).
- **Clarification Log**: Summary of clarified assumptions and questions resolved with the user.

## Safe Actions & Guardrails

- **Do Not Assume Unstated Business Rules**: Ask clarifying questions when user requirements permit multiple conflicting interpretations.
- **Do Not Over-Engineer Scope**: Stick strictly to what solves the user's articulated problem.
- **Avoid Implementation Leakage**: Focus on *what* the system must do and *why*, not the low-level code implementation details (which belong in `.agents/skills/specification` and `.agents/skills/architecture`).

## Validation & Verification

- Review the requirements against the INVEST criteria:
  - **I**ndependent
  - **N**egotiable
  - **V**aluable
  - **E**stimable
  - **S**mall
  - **T**estable
- Ensure every requirement maps to at least one acceptance criterion.

## Failure Handling & Rollback

- If conflicting requirements are discovered: isolate the conflicting statements, present trade-offs to the user, and request explicit prioritization before proceeding.
- If scope is too broad: decompose the requirements into prioritized phases (Phase 1: Core MVP, Phase 2: Enhancements).

## Success Criteria

- Zero ambiguity in user expectations and definitions of done.
- Unambiguous acceptance criteria that directly inform automated test cases.
- Clear separation between functional requirements, non-functional targets, and out-of-scope items.

## Anti-Patterns & Traps

- **Premature Implementation**: Jumping to writing code before knowing the exact acceptance criteria.
- **Vague Acceptance Criteria**: Writing "System should be fast and secure" instead of "P95 response time < 200ms under 100 concurrent requests".
- **Scope Creep**: Silently expanding the feature with unrequested capabilities.
- **Golden Plating**: Adding unnecessary complexity not required by the user.

## Lightweight Variant

For small tasks or single bug fixes:
- Summarize the requirement in 2-3 lines: Problem statement, expected behavior, and exact verification condition.
- Confirm with the user and proceed to implementation.
