---
name: brainstorming
description: Explore the option and scope space before fixing requirements - diverge on alternatives, candidate modules and risks, converge on a reasoned recommendation, and separate what is decided from what is still open. Read when starting a new product, a large feature, or any request whose shape is not yet settled.
---

# Brainstorming Skill

## Purpose & Scope

Widen the view before narrowing it. Requests usually arrive as one imagined solution; this skill makes the alternatives, the possible scope cuts and the risks visible first, then converges on a recommendation with its reasons, so that `.agents/skills/requirements` starts from a deliberate choice instead of the first idea. It produces options and a recommendation, never requirements, specifications or code.

It sits before Requirements in the SDD lifecycle (`docs/sdd.md`). Its open items are the agenda for `.agents/skills/grill-me`.

## When to Use

- A new product, system or major feature whose boundaries are not settled.
- A request that names a solution ("add X") without stating the problem behind it.
- Several plausible approaches exist and the trade-offs between them matter (cost, time, risk, operability).
- Scope must be cut to a first release and nobody has said what is in and out.
- Before an expensive or hard-to-reverse commitment (a vendor, a data model, a platform).

## Preconditions & Inputs

- The initial request or problem brief, in the user's words.
- Project context, when a repository already exists (`.agents/skills/project-discovery`).
- Known constraints: budget, deadline, team skills, regulations, existing systems that must be kept.
- Any prior decisions the user has already made; these are inputs, not options to reopen.

## Discovery Phase

1. **Restate the problem, not the solution**: Write one sentence for the problem and one for the outcome that would count as success. If the request only names a solution, derive the problem it is meant to solve and mark that derivation as an assumption.
2. **Identify actors and contexts**: Who uses it, who operates it, who pays for it, and who is affected without using it.
3. **Collect fixed constraints**: Separate constraints (cannot change) from preferences (can be traded). Record the source of each constraint.
4. **Find prior art in reach**: Existing modules in the repository, platform features, or off-the-shelf services that already solve part of the problem (`.agents/skills/minimal-change`: reuse before adding).
5. **Note what is already decided**: Anything the user stated as fixed goes straight to the Decided list and is not brainstormed again.

## Workflow & Method

```mermaid
flowchart TD
    A["Problem & outcome statement"] --> B["Diverge: approaches"]
    A --> C["Diverge: candidate modules / capabilities"]
    A --> D["Diverge: risks & unknowns"]
    B --> E["Evaluate against constraints & criteria"]
    C --> E
    D --> E
    E --> F["Converge: recommendation with reasons"]
    F --> G["Split: Decided / Open / Parked"]
    G --> H["Hand open items to grill-me, decided ones to requirements"]
```

1. **Diverge on approaches**: List at least three genuinely different ways to reach the outcome, including the minimal one (process change, manual step, existing tool, buy instead of build) and a "do nothing yet" baseline. Do not judge during this step.
2. **Diverge on scope**: List candidate modules or capabilities as a flat inventory. For each, note the value it delivers and who needs it. Mark the ones without which the outcome is not reached as candidate core.
3. **Diverge on risks and unknowns**: Technical (feasibility, scale, integration), product (adoption, workflow fit), legal and privacy (personal data, minors, payments, regulated markets: see `.agents/skills/compliance-scoping`), operational (who runs it, cost over time) and delivery (skills, deadline).
4. **Define evaluation criteria**: Derive 3 to 6 criteria from the constraints and the success statement (for example time to first release, running cost, operational load, reversibility, risk exposure). Weight them only if the user has expressed priorities; otherwise list them unweighted.
5. **Evaluate**: Score or rank each approach against the criteria in a table. State the evidence or assumption behind each judgment; an unsupported score is an open item, not a fact.
6. **Converge**: Recommend one approach and one first-release scope. Give the reasons, the main trade-off accepted, and what would make you change the recommendation (the reversal trigger).
7. **Separate the outcome into three lists**:
   * **Decided**: confirmed by the user or forced by a stated constraint, with its source.
   * **Open**: needs a user decision or more information; each item phrased as a question with the options seen so far.
   * **Parked**: deliberately deferred ideas (later phases, nice-to-have), so they are not lost and do not creep back into scope.
8. **Hand off**: Open items become the agenda for `.agents/skills/grill-me`; the recommendation and Decided list become input to `.agents/skills/requirements`.

## Outputs & Artifacts

- **`docs/brainstorm.md`** containing:
  * Problem and success statement.
  * Constraints (with source) and preferences.
  * Approaches considered, the evaluation table and the criteria used.
  * Module or capability inventory with candidate core marked.
  * Risk and unknown register.
  * Recommendation, accepted trade-off and reversal trigger.
  * Decided, Open and Parked lists.
- When the session is part of a phased project (`.agents/skills/phase-orchestration`), the phase handoff points to this file instead of duplicating it.

## Safe Actions & Guardrails

- **Options, not commitments**: Nothing in a brainstorm is a requirement until it is confirmed; label the recommendation as a recommendation.
- **Do not reopen decided items**: Items the user already fixed are recorded, not debated, unless a discovered constraint makes them impossible; then raise the conflict explicitly.
- **No stack lock-in by default**: Name technologies only when a constraint forces them or the user asked; otherwise describe capabilities ("a relational store", "a payment provider").
- **Keep the minimal option on the table**: Always include the smallest approach that could work, even if you do not recommend it.
- **No code, no scaffolding**: Brainstorming writes only `docs/brainstorm.md`.
- **Flag regulated territory early**: Personal data, payments, minors, health or location data trigger a note to run `.agents/skills/compliance-scoping` before requirements are fixed.

## Validation & Verification

- At least three distinct approaches were considered, including a minimal one; each has a stated reason it was or was not recommended.
- Every evaluation judgment cites evidence or is marked as an assumption.
- Every item in the module inventory is in exactly one of: candidate core, later phase (Parked) or rejected (with reason).
- Every Open item is a question with options; none is a vague topic ("think about payments").
- The recommendation states a reversal trigger.
- The user has reviewed the Decided list; anything not confirmed is moved to Open.

## Failure Handling & Rollback

- **The user rejects the recommendation**: Record their choice as Decided, keep the rejected recommendation in the document with its reasons, and re-check that the chosen option does not violate a hard constraint.
- **Constraints conflict** (for example deadline versus scope): Present the conflict as an Open item with the trade-off options; do not resolve it silently.
- **Too many unknowns to converge**: Recommend a time-boxed spike or a question round (`.agents/skills/grill-me`) instead of a premature recommendation, and say which unknown blocks convergence.
- **Brainstorm drifts into solution design**: Stop, move the detail to Parked as a note for `.agents/skills/specification` or `.agents/skills/architecture`, and return to option level.

## Success Criteria

- The team can explain why the chosen approach beat the alternatives, in one paragraph.
- First-release scope is explicit, and so is what was left out.
- Every remaining uncertainty is a concrete question with an owner (the user or a third party).
- Requirements work can start without rediscovering options.

## Anti-Patterns & Traps

- **Single-option brainstorm**: Listing one approach and calling it analysis.
- **Strawman alternatives**: Adding deliberately weak options so the favorite wins.
- **Feature dumping**: An inventory with no core marked, which turns every idea into scope.
- **Hidden decisions**: Writing an assumption as if it were decided because it seemed obvious.
- **Premature technology choice**: Picking frameworks or vendors before the problem and constraints are clear.
- **Endless divergence**: Never converging; the recommendation is the point of the exercise.
- **Ignoring the do-nothing baseline**: Without it, the value of building anything is never tested.

## Lightweight Variant

For a modest feature or a bounded change:
- Write a short section in the working notes (or at the top of `docs/requirements.md`): problem in one line, two or three approaches with one-line trade-offs, the recommendation with its reason, and the open questions.
- Confirm the recommendation with the user and continue to requirements.
