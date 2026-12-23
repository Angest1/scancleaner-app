---
name: reframe-game
description: Turn vague game requests ("the jump feels stiff", "combat is chaotic", "the HUD is dizzying") into exact industry techniques with starting numbers before coding. Read on /reframe-game, a new game or gameplay module, a juice pass, or a rework of movement, combat, camera, audio, difficulty or HUD.
metadata:
  pack: games
---

# Reframe Game

## Purpose & Scope

Precise vocabulary is executable. Produce a measurable spec, on any engine, before code. Engine rules stay in `web-game-dev` and `desktop-game-dev`; apps and APIs use `reframe-app`.

## When to Use

- `/reframe-game`, or vague feedback on feel, difficulty, readability or perceived speed.
- New prototype or gameplay module, juice pass, core mechanic refactor.

Skip it for constant tweaks, typos, build errors, broken shaders, infrastructure or any specific, deterministic bug.

## Preconditions & Inputs

The complaint in the user's words, genre, engine, target frame rate.

## Discovery Phase

Read the current mechanic and its constants. In `references/game-craft-lexicon.md`, search `{#anchor}` and read only that section.

## Workflow & Method

1. **Pick anchors.** New project or general polish: `#presets` first, then only what it needs.

| Problem | Anchor |
|---|---|
| Jump, control, input | `#movement` |
| Hits, enemies, weapons | `#combat-juice` |
| Camera, visibility | `#camera` |
| Unfair, frustrating | `#fair-cheating` |
| Sound | `#audio` |
| HUD, AI, speed, netcode | `#ui-ux-arch` |

2. **Select 5 to 8 techniques** by exact English name (fewer for one mechanic). Drop those that add noise.
3. **Set numbers** as exposed constants: `coyoteTimeMs = 110`, `hitstopMs = 45`, `maxAttackTokens = 2`, `fallGravityMultiplier = 1.6`. Never adjectives.
4. **Gate architecture.** Name the safeguard each technique needs: Object Pooling (particles, decals), Fixed Timestep (physics, ticks), Spatial Hash Grid (hordes), Liveness/Deadlock Freedom (state machines).

## Outputs & Artifacts

`Technique | Starting value | Where it applies | Risk/Guardrail`, then the rewritten spec. If the user asked to implement, continue with it.

## Safe Actions & Guardrails

- Respect Read-Before-Write and existing tuned values.
- Offer reduced motion for shake, flash and hitstop.

## Validation & Verification

Every row has a number, a real file or system and a safeguard. Test timing windows at 30 and 144 fps.

## Failure Handling & Rollback

If it feels worse, revert one constant at a time. If the cause is a bug, use `debugging`.

## Success Criteria

Another agent can build the spec without asking what "better" means.

## Anti-Patterns & Traps

Loading the whole lexicon, stacking every effect, hiding bugs under juice, magic numbers in logic.

## Lightweight Variant

One mechanic: one anchor, 1 to 3 techniques, table only.
