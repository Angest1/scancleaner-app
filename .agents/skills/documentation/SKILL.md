---
name: documentation
description: Author and maintain high-quality system documentation, READMEs, API references, Architecture Decision Records (ADRs), setup guides, and changelogs. Read when writing or updating documentation.
---

# Technical Documentation Skill

## Purpose & Scope

Author, organize, and maintain accurate, clear, and actionable technical documentation. This skill ensures that documentation remains a living asset synchronized with the actual codebase rather than a stale archive of obsolete assumptions.

## When to Use

- When writing or updating project READMEs, onboarding guides, or contributing guidelines.
- When documenting public APIs, SDKs, CLI commands, or data schemas.
- When authoring Architecture Decision Records (ADRs) to record structural choices.
- When creating release notes, migration guides, and changelog updates.

## Preconditions & Inputs

- Accurate code implementation and verified test suites.
- Specification documents (`SPEC.md`) and requirements (`requirements.md`).
- Established documentation directory conventions (e.g., `docs/`, `templates/`).

## Discovery Phase

1. **Audit Existing Documentation**: Check the state of `README.md`, `docs/`, `AGENTS.md`, and inline docstrings.
2. **Identify Drift & Inaccuracies**: Compare documented setup instructions, endpoints, and environment variables against actual working code.
3. **Determine Audience**: Clarify whether documentation is targeted at end users, external API consumers, internal maintainers, or autonomous coding agents.

## Workflow & Method

```mermaid
flowchart TD
    A["Codebase / Architecture / Feature"] --> B["Identify Target Audience & Document Purpose"]
    B --> C["Verify Real Working Commands & Code Signatures"]
    C --> D["Structure Document using Standard Templates"]
    D --> E["Author Concise, Actionable Prose with Code Examples"]
    E --> F["Add Visual Diagrams (Mermaid) where Helpful"]
    F --> G["Cross-Link Related Docs & Update Indexes"]
```

1. **Document Structure & Formatting**:
   * Use clean GitHub Flavored Markdown (GFM).
   * Structure with hierarchical headers (`#`, `##`, `###`), tables, bullet points, and syntax-highlighted code blocks.
   * Embed Mermaid diagrams for workflows, lifecycles, and architecture maps.
2. **Documenting APIs & Interfaces**:
   * Clearly state: Endpoint / Function name, Method / Protocol, Input parameters & types, Output schema, Error codes, and a minimal runnable example.
3. **Documenting Architecture & Decisions**:
   * Use standard ADR format: Status, Context, Decision, Consequences (Pros & Cons), Alternatives Considered.
4. **Code Comments & Docstrings**:
   * Follow the golden rule: Comments explain **WHY** non-obvious code exists, never merely narrate **WHAT** the code is doing.
   * Document public functions, types, and exported symbols with concise type signatures and parameter explanations.
5. **Living Documentation Discipline**:
   * Whenever code behavior changes, update the corresponding documentation in the **same commit**.
   * Never leave conflicting documentation alive; delete or replace stale guides immediately.

## Outputs & Artifacts

- **Project README & Guides**: Clear `README.md`, `CONTRIBUTING.md`, `SECURITY.md`.
- **Architecture Documentation & ADRs**: Updated `docs/architecture.md` and `docs/decisions/`.
- **API References & Changelogs**: Up-to-date documentation matching implemented code.

## Safe Actions & Guardrails

- **Document Only What Exists**: Never document speculative, planned, or unverified features as if they were live.
- **Never Include Real Secrets**: Ensure all configuration examples use obvious dummy placeholders (`YOUR_API_KEY_HERE`, `example.com`).
- **Keep Documentation Compact**: Avoid verbose fluff; focus on actionable information and verified examples.

## Validation & Verification

- Test all documented commands and code snippets in a clean shell to verify they work as written.
- Check all internal markdown hyperlinks to ensure zero broken links.

## Failure Handling & Rollback

- If documentation conflicts with the code implementation: the verified working code and tests are the single source of truth; update the documentation to match reality.

## Success Criteria

- Complete, accurate, and navigable documentation.
- All code examples are syntactically valid and runnable.
- Architecture and design decisions are formally preserved in ADRs.
- Zero broken links or outdated instructions.

## Anti-Patterns & Traps

- **Stale Documentation**: Updating code while leaving outdated setup instructions or API parameters in docs.
- **Narrating the Code**: Writing comments like `// increment i by 1: i++`.
- **Fictional Examples**: Providing code examples that fail to compile or use deprecated APIs.
- **Wall of Unstructured Text**: Writing massive paragraphs without headings, tables, or lists.

## Lightweight Variant

For small feature documentation:
- Add a 3-line docstring to the public method and update the parameter table in the README or docs.
