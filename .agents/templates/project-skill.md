---
name: <short-domain-name>
description: <One sentence on what the subsystem does and its main rules.> Read before touching `<main file or symbol>`, `<second file>`, `<ENV_VARIABLE>` or <the behavior in plain words>.
metadata:
  kind: project
  extends: <base-skill-name>
---

> Template for a project skill (overlay). Copy to `.agents/skills/<name>/SKILL.md`, fill it with what the code really does, delete this note and every placeholder. Keep it factual: the implemented code wins. A section with nothing real to say is deleted, except the required ones marked (required).
>
> Why it exists: the base skill (`extends`) states what must always be true; this skill records how THIS repository does it, where it deviates and why, so the next agent does not rediscover it.

# <Subsystem title>

## Purpose and scope (required)

Who gets what, where, and under which policy. Decisions that are not obvious from one file: audiences, plans, environments, routes, what is deliberately excluded. A short table of the main entities (placements, jobs, roles, endpoints) is better than prose.

## Files (required)

Every path an agent must read or edit for this subsystem, one per line, with its responsibility. Real paths only (the sync check reads this section).

```
path/to/contract.ts        what it owns (single source of truth for X)
path/to/service.ts         what it does
path/to/ui/Component.tsx   where it renders
path/to/tests/feature.spec.ts   what it proves
```

## Rules

Group by layer (server, client, data, infrastructure). State contracts and invariants, the single source of truth for each rule, and the reason behind each non-obvious constraint. Name real symbols, configuration keys and limits. Do not restate what a reader gets by opening one file.

## Control coverage (required when `extends` is set)

One row per control of every extended base skill. Statuses: `met`, `partial`, `gap`, `accepted`, `n/a`. `met` needs evidence (a path or a test name in backticks); `partial`, `gap`, `accepted` and `n/a` need a note with the reason. Never delete a row to make a gap disappear.

| ID | Status | Evidence | Notes |
|---|---|---|---|
| XXX-01.1 | met | `path/to/file.ts` | |
| XXX-01.2 | accepted | | Decision and date; link to the decision record |

## Accepted residual risk

Risks knowingly accepted, with the mitigations in place and the condition that would reopen the decision. Include the date and who decided.

## Manual steps

What cannot be done from the repository (provider dashboards, registrations, DNS, secrets, legal review), in order, with how to verify each.

## Tests

The tests that guard this subsystem and what each proves; the command to run them.

## Common errors / traps (required)

Mistakes that look right and break. How to extend the subsystem correctly (for example, the checklist to add a new placement, job or endpoint).

## Upstream candidates (required)

Generic lessons learned here that belong in the base library, one per line. The library maintainer harvests unchecked items; mark `[x]` and add the library version once promoted.

- [ ] `<base-skill>`: <generic lesson, in one sentence> (evidence: `path` or incident)
