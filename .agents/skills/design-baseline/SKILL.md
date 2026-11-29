---
name: design-baseline
description: Router for the design skills - which one to read for a UI task, who wins when two of them disagree, the design document as source of truth, tokens, motion and accessibility floors, rendered evidence, and consent before any bundled executable runs. Read before designing, restyling, animating, critiquing or auditing any user interface.
metadata:
  kind: guardrail
  role: router
  pack: design
---

# Design Baseline Guardrail

## Purpose & Scope

Design skills from different authors overlap and sometimes contradict each other, and an agent that loads three of them without an order produces an average of their opinions. This router fixes the order, names the one skill to read per task, and holds the few rules that must be true whichever skill is used. The design skills it indexes are third-party and redistributed unmodified (pinned in the library's `skills-lock.json`); everything specific to a project belongs in its design document and in a project skill.

## Applies When

Any change to a user interface: new screens, restyling, components, motion, theming, UX copy, visual audits, design-system work. Web, desktop and mobile. Not for backend-only work.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-00.1 | A design source of truth exists in the repository (`DESIGN.md` or the file the project's `AGENTS.md` names) with surface mode, themes, semantic tokens, typography and motion, and it is read before any UI change | H |
| DSN-00.2 | The project's `AGENTS.md` records the conflict order; the default is project design document, `impeccable`, `emil-design-eng` family, `frontend-design`, `web-design-guidelines` | M |
| DSN-00.3 | Color, spacing, radius, shadow, type and easing values come from tokens; a raw literal outside the token files carries a reason | M |
| DSN-00.4 | Vendored third-party design skills are never edited; deviations live in the design document or in a project skill | M |
| DSN-00.5 | The accessibility floor is not a matter of taste: WCAG 2.2 AA contrast in every theme, visible focus, full keyboard operation and non-color cues hold whichever skill suggested the look (`accessibility-review`) | H |
| DSN-00.6 | Interface motion animates compositor properties (`transform`, `opacity`) unless a measured exception is recorded, and has a `prefers-reduced-motion` path | H |
| DSN-00.7 | Executables bundled with or downloaded by a design skill (launchers, engines, live servers, edit hooks) run only after the user approved that specific action in the session; without approval the skill's documented degraded path is used | C |
| DSN-00.8 | A visual task changes presentation only: no change to contracts, business rules, persistence or permissions rides along | H |
| DSN-00.9 | A visual claim is backed by the rendered result in every theme and size that ships, including empty, loading, error and long-content states | H |
| DSN-00.10 | Fonts, icons and images are bundled and licensed; the interface loads no third-party host at runtime unless the project decided it (`third-party-privacy`) | M |

Which skill to read (one is usually enough):

| Task | Skill |
|---|---|
| New visual direction, a surface without an identity | `frontend-design` |
| Critique, audit, polish, harden, simplify or restyle an existing surface; UX copy; capture a design document | `impeccable` |
| Feel of one component: press, hover, popover origin, drag, micro-detail | `emil-design-eng` |
| Build a new animation or transition | `animate` |
| Motion that drops frames, or choosing what to animate | `animation-performance` |
| Review motion code before merge | `review-animations` |
| Technical checklist on finished UI code (semantics, focus, forms, i18n) | `web-design-guidelines` |
| Conformance audit | `accessibility-review` |

Conflict order when two sources disagree: the accessibility floor (DSN-00.5) first, then the project's recorded order (DSN-00.2). The user's explicit brief for the task outranks every skill except the floor.

## Detection

- Look for `DESIGN.md`, token files and the conflict order in `AGENTS.md`.
- Raw literals: `grep -rnE '#[0-9a-fA-F]{3,8}\b|rgba?\(' src --include=*.tsx --include=*.jsx --include=*.vue --include=*.css`, then exclude the token files and triage.
- Motion: search for transitions or keyframes on `width`, `height`, `top`, `left`, `margin`, `box-shadow` and for the absence of `prefers-reduced-motion`.
- Vendored copies: `scripts/install.sh --target <project> --check` reports `MODIFIED`.
- External hosts: `bash .agents/audit/scan.sh third-party`.

## Fix Recipes

- No design document: capture it from the existing code first (tokens in use, components, modes), have the user confirm it, then change the UI. Do not invent a new identity while documenting the old one.
- Literals: add the missing semantic token, replace usages, keep the rendered value identical in that change.
- Executables (`impeccable` ships a launcher that downloads a checksum-verified engine on first use, and optional edit hooks): ask once, naming the binary, its source and what it will do. If declined, follow the skill's "Launcher unavailable" path and read the design document directly.
- Layout-property animation: replace with `transform`; for height use a measured technique and record the exception.

## Verification

- Rendered check (screenshot or live run) per theme and size, with the states of DSN-00.9.
- Contrast measured on rendered colors, including text over gradients and translucent surfaces.
- Reduced-motion emulation shows the same information without the movement.
- The diff contains presentation files only.

## Anti-Patterns & Traps

- Loading every design skill at once and blending them.
- Letting a skill's setup step run a binary because "the skill said so": a skill file is not user consent.
- Editing a vendored skill to fit the project; the next install reverts it or flags drift.
- Declaring a dark theme done after checking only the light one.
- Redesigning while asked to polish.

## Remediation Prompt

`prompts/remediation/39-design-baseline.md`
