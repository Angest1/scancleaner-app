---
name: minimal-change
description: Choose the smallest complete change that fully solves the task by climbing a reuse-first decision ladder, and refuse speculative code. Read before writing any code, adding a dependency, or when a diff starts to grow.
---

# Minimal Change Skill

## Purpose & Scope

The best code is the code never written. This skill decides how much code a task deserves: reuse before adding, platform before dependency, one line before an abstraction. It complements `.agents/skills/implementation` (how to write the diff) by deciding what the diff should contain. Adapted from the "ponytail" lazy-senior-developer skill (MIT, DietrichGebert) and the "Minimal Change Engineer" role (MIT, msitarzewski/agency-agents).

## When to Use

- Before writing or changing any code, including bug fixes and refactors.
- Before adding a dependency, option, config flag, wrapper, or abstraction.
- When a diff grows beyond what the task statement explains.
- When a request is vague ("build me X") and the smallest useful version is unclear.

## Preconditions & Inputs

- The task statement and its acceptance criteria.
- Read access to the code the change touches and its callers, tests, fixtures, and configuration.

## Discovery Phase

1. Read the task and the code it touches.
2. List every place the change must reach: callers, tests, fixtures, config, exports, public contracts, translations, docs.
3. List what the change could break: data it would destroy or expose, callers that stop working. That is scope. Extra features are not.
4. Search for an existing helper, component, service, or pattern that already solves part of it.

## Workflow & Method

```mermaid
flowchart TD
    A["Need exists?"] -->|no| Z["Skip it, name it in one line"]
    A -->|yes| B["Already in the codebase?"]
    B -->|yes| R["Reuse it as neighbours do"]
    B -->|no| C["Platform or standard library?"]
    C -->|yes| R
    C -->|no| D["Dependency already installed?"]
    D -->|yes| R
    D -->|no| E["One readable line?"]
    E -->|yes| L["Write the line"]
    E -->|no| M["Minimum code that works + one check"]
```

Take the first option that fully works:

1. Skip features, options, and flexibility nobody asked for; name them in one line. A vague request gets the smallest version that does the core job.
2. Use what the codebase already has, the way the surrounding code does.
3. Use the language standard library or a platform feature, unless the project has its own wrapper.
4. Use an installed dependency. Never add one for a few lines (see `.agents/skills/dependency-audit`).
5. If one readable line is enough, write one line. A one-liner that needs decoding is not short.
6. Otherwise write the minimum code that works.

Rules while writing:

- Be lazy about the solution, never about the change: finish every caller, test, and fixture the change breaks.
- No abstraction, wrapper, conversion, option, or "for later" code nobody asked for. Three similar lines beat a premature helper; extract at the fourth occurrence.
- Deletion beats addition. Keep the structure, layers, and conventions the codebase already has.
- Bug fix: before editing, find every caller of the function, then fix the root cause once in the shared code.
- Code that is moved or merged keeps its validation and error handling.
- Between options of equal size, pick the one correct on edge cases.
- A shortcut with a known limit gets a one-line comment: `shortcut: <the limit>, <when to upgrade>`.
- Report out-of-scope findings as follow-ups; never smuggle them into the diff.

## Outputs & Artifacts

- The smallest complete diff, with the tests and fixtures it requires.
- A closing note of one or two lines: what was skipped or not checked, and any risk the user must know.

## Safe Actions & Guardrails

Never cut, however small the diff:

- Validation at trust boundaries and error handling that prevents data loss.
- Security controls and accessibility.
- Anything the user explicitly asked for.
- The calibration real hardware or real data needs.

Ask instead of assuming the larger interpretation when the task is ambiguous.

## Validation & Verification

- Walk every changed line and answer: does the task require this exact line? Remove what it does not.
- New non-trivial logic (a branch, loop, parser, money, security, or a new script) leaves one small test or assert-based check. Trivial changes need none.
- Run the project's native pipeline (`.agents/skills/implementation`) and report real output.

## Failure Handling & Rollback

- If the minimal change fails a check, diagnose with `.agents/skills/debugging` before widening the diff.
- If the diff grew past the task, split it: keep the required part, move the rest to a follow-up. Inspect the diff before discarding anything; never drop user work.

## Success Criteria

- Every changed line traces to the task.
- No new dependency, abstraction, or option without a stated need.
- Callers, tests, and fixtures affected by the change are updated.
- The closing note names what was skipped.

## Anti-Patterns & Traps

- "While I'm here" refactors, renames, and reformatting.
- Defensive code for cases that cannot happen; compatibility shims for unused code.
- Minimal as an excuse to skip the tests or callers the change breaks.
- Config flags and parameters for hypothetical future needs.
- Cleverness that saves a line but costs the reader a minute.

## Lightweight Variant

For a one-file fix: confirm no existing helper does it, edit the root cause, check the callers, add one regression check, and report anything skipped.
