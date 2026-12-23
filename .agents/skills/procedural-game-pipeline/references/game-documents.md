# Game Documents

What each document must answer, and how it stops growing. Use the repository templates where they exist: `templates/decision-record.md` for ADRs, `templates/implementation-plan.md` for a milestone plan, `templates/specification.md` for a data or save format.

| Document | Answers | Never contains |
|---|---|---|
| `docs/GDD.md` | what the player does, with initial numbers | nodes, classes, file paths |
| `docs/TDD.md` | how the systems are built and their budgets | damage values, story |
| `docs/ASSET_CONTRACT.md` | what an asset file must contain | how it looks good |
| `docs/ADR/NNN-*.md` | one costly decision, its options and its price | several decisions |
| `docs/ROADMAP.md` | order, exit criteria, current state | design detail |
| `docs/WORKING.md` | exact commands, disk care, how to close a session | opinions |
| `docs/ASSET_ISSUES.md` | known visual differences | fixed problems without a date |

## GDD

1. One paragraph: who the player is, what they do, why they repeat it.
2. The core loop in five steps or fewer.
3. Table of actions: input, effect, cost, recovery, first numbers.
4. Table of characters: role, silhouette, strength, weakness.
5. Progression: what grows, at which level, what it changes in play.
6. Enemies and pacing by time.
7. **Vertical slice**: the exact subset of all the above that milestone 1 contains, and what it leaves out.

## TDD

1. Engine and renderer, with a link to the ADR and to the engine skill.
2. Folder tree and the owner of each folder.
3. State machines with states, events and forbidden transitions.
4. The fixed clock and what runs on it.
5. Data: what is a resource, what is saved, format version.
6. Budgets: frame time by feature, draw calls, texture memory, target hardware.
7. Tests: which rules run without a window.

## Vertical slice

It is not a prototype. A prototype answers one question and is thrown away. The slice has final quality in a small space: one place, one playable character, one enemy family, sound, menu, pause and a measured frame time on the target hardware. If it cannot reach that quality, cut scope before adding content.

## Definition of done

Each roadmap item uses one of these forms:

- **Code**: the test command, the expected count, and the gate of the engine skill.
- **Asset**: the generator command, the contract check, the preview folder and who approved it on which date.
- **Feel**: a recording or a build, the person who played it, and the values that were changed.

"Works", "looks good" and "implemented" are not definitions of done.

## Roadmap

```markdown
## M1 - Vertical slice (open)
| # | Deliverable | Done when | Executor | State |
|---|---|---|---|---|
| 1 | Hero character | contract check passes; previews approved by the user | model and effort | pending |
```

One milestone is open. Items that appear on the way go to the backlog, not to the open milestone. If the executor changes, record it.
