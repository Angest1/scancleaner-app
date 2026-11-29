---
name: accessibility-review
description: Audit user interfaces against WCAG 2.2 AA with keyboard, assistive-technology, and contrast checks, and report prioritized remediation. Read when adding or changing any UI component, form, dialog, navigation, or visual state.
---

# Accessibility Review Skill

## Purpose & Scope

Make sure every interactive surface works for keyboard, screen-reader, low-vision, and reduced-motion users. Applies to web, mobile, and desktop interfaces. Adapted from the "Accessibility Auditor" role of msitarzewski/agency-agents (MIT).

## When to Use

- Adding or changing a component, form, dialog, menu, table, or navigation.
- Introducing a new color, state indicator, animation, or custom control.
- Before releasing a UI change (`.agents/skills/release-validation`).
- When reviewing a UI diff (`.agents/skills/code-review`).

## Preconditions & Inputs

- The changed screens or components, runnable if possible.
- The project's design tokens and component library, if any.
- The target standard (default: WCAG 2.2 level AA) and platforms.

## Discovery Phase

1. Identify the UI stack and its native accessibility tooling (linters, automated checkers, platform inspectors) from the manifests.
2. Find the shared components and tokens; reuse them before custom controls.
3. List the states each component can show: default, hover, focus, active, disabled, loading, error, empty.

## Workflow & Method

1. **Semantics first**: use the native element for the job; add roles and ARIA only when no native element exists.
2. **Keyboard**: every control reachable and operable, logical order, visible focus, no trap, Escape closes overlays, focus moves into a dialog and returns on close.
3. **Names, roles, states**: icon-only controls have accessible names; form fields have labels and programmatic error messages; state changes (expanded, selected, busy) are exposed.
4. **Perceivable**: contrast at least 4.5:1 for text and 3:1 for UI components in every theme; state never conveyed by color alone; text resizes and reflows; touch targets large enough.
5. **Dynamic content**: notifications and async results announced through live regions without stealing focus.
6. **Motion**: honor the reduced-motion preference; no flashing content.
7. **Manual pass**: automated tools find only part of the issues; walk the main flow with keyboard only, then with a screen reader when available.
8. **Report** each issue with location, rule violated, impact, and fix, ranked critical, serious, moderate, minor.

## Outputs & Artifacts

- An audit list ordered by severity, with a concrete remediation per item and what already works.

## Safe Actions & Guardrails

- Never remove focus outlines without a visible replacement.
- Never add ARIA that contradicts native semantics; wrong ARIA is worse than none.
- Do not claim conformance from an automated scan alone.
- Do not rely on color alone for state, errors, or required fields.

## Validation & Verification

- Run the project's automated accessibility checks if present and report real output.
- Record which manual checks were performed (keyboard, screen reader, zoom, contrast) and which were not.

## Failure Handling & Rollback

- A critical or serious issue blocks release; fix it or revert the UI change.
- If tooling is unavailable, state it plainly and list the manual checks completed.

## Success Criteria

- Every interactive element is keyboard operable with a visible focus state and an accessible name.
- Contrast, state indication, and reduced-motion requirements are met in all themes.
- Findings are reported with severity; none critical or serious remain open.

## Anti-Patterns & Traps

- Clickable generic containers instead of native controls.
- Placeholder text used as the only label.
- Tooltips or menus reachable only on hover.
- Auto-moving focus on every update; toasts that vanish before they can be read.
- Treating accessibility as a final polish step instead of part of the component.

## Lightweight Variant

For a small UI tweak: tab through the changed control, confirm focus visibility, name, state exposure, and contrast, and note the checks done.
