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

Routes UI tasks to the single right design skill, defines conflict resolution when design skills overlap, and sets the non-negotiable UI baseline. Third-party design skills are vendored unmodified (`skills-lock.json`); project specifics belong in `DESIGN.md` and project skills.

For vague requests, new modules and large refactors of a web, SaaS or API project, read `reframe-app` first (when installed): it turns them into named techniques with budgets.
A new product starts from the presets in its lexicon (`#presets`). The controls below still decide how the interface is built.

## Applies When

Any UI change (screens, restyling, components, motion, theming, UX copy, visual audits, design systems) across web, desktop, or mobile. Not for backend-only work.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-00.1 | A design source of truth exists (`DESIGN.md` or the file named in `AGENTS.md`) with surface mode, themes, semantic tokens, typography, and motion, and is read before any UI change | H |
| DSN-00.2 | `AGENTS.md` records the conflict order; default: `DESIGN.md` > Internal UI/UX Standard (`ui-ux-core`, `ui-motion-ergonomics`, `ui-anti-slop-audit`) > `impeccable` > `emil-design-eng` family > `frontend-design` / `design-taste-frontend` / `ui-ux-pro-max` > `web-design-guidelines` | M |
| DSN-00.3 | Color, spacing, radius, shadow, type, and easing values come from tokens; raw literals outside token files carry a reason | M |
| DSN-00.4 | Never edit vendored third-party design skills; record deviations in `DESIGN.md` or a project skill | M |
| DSN-00.5 | Accessibility floor is non-negotiable: WCAG 2.2 AA contrast in every theme, visible focus, full keyboard operation, and non-color cues (`accessibility-review`) | H |
| DSN-00.6 | Motion animates compositor properties (`transform`, `opacity`) unless a measured exception is recorded, and supports `prefers-reduced-motion` | H |
| DSN-00.7 | Executables/downloads bundled with a design skill (launchers, engines, servers, edit hooks) run only after explicit user approval in the session; otherwise use the degraded path | C |
| DSN-00.8 | Visual tasks change presentation only: no contract, business-rule, persistence, or permission changes ride along | H |
| DSN-00.9 | Visual claims are backed by rendered checks across every shipped theme, viewport, and state (empty, loading, error, long content) | H |
| DSN-00.10 | Fonts, icons, and images are bundled and licensed; no runtime third-party host loads unless explicitly decided (`third-party-privacy`) | M |

**Progressive disclosure — read only the skill needed for the active task:**

| Task | Skill |
|---|---|
| Mandatory technical UI/UX baseline (forms, hit areas, CLS, theme flash, errors, toasts, OG) | `ui-ux-core` |
| Motion physics, choreography, ergonomics, `prefers-reduced-motion` | `ui-motion-ergonomics` |
| Anti-AI-Design-Slop (20 banned patterns) and pre-delivery self-audit | `ui-anti-slop-audit` |
| Mobile navigation (hamburger) menu: icon, panel, focus trap, scroll lock | `mobile-nav-menu` |
| Floating contact and social hub (chat, social, phone, email links) | `social-hub` |
| New SaaS / Web App visual direction | `frontend-design` |
| Landing page / brand art direction and visual validation | `design-taste-frontend` |
| Industry design systems, palettes, and typography pairings | `ui-ux-pro-max` |
| Critique, audit, polish, simplify, UX copy, or capture `DESIGN.md` | `impeccable` |
| Component micro-interactions (press, hover, popover origin, drag) | `emil-design-eng` |
| Build a new animation or transition | `animate` |
| Motion dropping frames / property selection | `animation-performance` |
| Review motion code before merge | `review-animations` |
| Technical UI checklist (semantics, focus, forms, a11y, perf) | `web-design-guidelines` |
| Conformance audit | `accessibility-review` |

Conflict precedence: `DSN-00.5` accessibility floor > user's explicit task brief > recorded project order (`DSN-00.2`).

## Detection

- Check for `DESIGN.md`, token files, and conflict order in `AGENTS.md`.
- Raw literals: `grep -rnE '#[0-9a-fA-F]{3,8}\b|rgba?\(' src --include=*.tsx --include=*.jsx --include=*.vue --include=*.css` (exclude token files).
- Motion: search for transitions/keyframes on `width`, `height`, `top`, `left`, `margin`, `box-shadow` or missing `prefers-reduced-motion`.
- Vendored drift: `scripts/install.sh --target <project> --check`; external hosts: `bash .agents/audit/scan.sh third-party`.

## Fix Recipes

- Missing `DESIGN.md`: capture current tokens/components/modes from existing code, confirm with user, then edit UI.
- Raw literals: add semantic token and replace usages preserving rendered values.
- Bundled executables (e.g., `impeccable` launcher): ask once naming binary, source, and action; if declined, follow the degraded path.
- Layout-property animation: switch to `transform` or record a measured exception.

## Verification

- Rendered check per shipped theme/size covering empty, loading, error, and long-content states (`DSN-00.9`).
- Contrast verified on rendered surfaces (including gradients/translucency); `prefers-reduced-motion` preserves all information; diff is presentation-only.

## Anti-Patterns & Traps

- Loading multiple overlapping design skills at once; running bundled binaries without session consent; editing vendored skills; checking only light mode; redesigning when asked to polish.

## Remediation Prompt

`prompts/remediation/39-design-baseline.md`
