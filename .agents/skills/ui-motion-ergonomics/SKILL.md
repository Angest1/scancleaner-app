---
name: ui-motion-ergonomics
description: Motion, interaction choreography, and perceptual ergonomics standard for UI - staggered list rows, 250ms ease-out dropdowns, shorter exits, 0.95 popover origins, squash-and-stretch, anticipation, follow-through, arc trajectories, ease-in-out moves, zero bounce on everyday UI, pulse-to-confirm, in-place element expansion, blurred icon crossfades, rubber-banding, mask reveals, staged focus, Fitts's Law, Hick's Law, Doherty Threshold (< 400ms), compositor-only properties, and prefers-reduced-motion. Read before adding or reviewing any animation, transition, gesture, or interactive flow.
metadata:
  kind: guardrail
  pack: design
---

# UI Motion, Interaction & Ergonomics

## Purpose & Scope

Defines the mandatory motion physics, micro-interaction choreography, and perceptual ergonomics rules for every interface. Ensures motion feels responsive, physically grounded, and accessible—never sluggish, distracting, or layout-thrashing.

**Mandatory Transversal Rule**: Always honor `prefers-reduced-motion: reduce` by collapsing spatial animations to gentle fades or instant transitions, and animate only compositor-friendly properties (`transform` and `opacity`).

## Applies When

Any component or screen with transitions, keyframe animations, dropdowns, popovers, modals, lists, icon toggles, draggable gestures, scroll carousels, multi-step flows, or interactive feedback.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-02.1 | Stagger list rows: stagger list/row entrances by `30-40ms` per index, capping stagger at the first `~8` items so lists never feel slow | M |
| DSN-02.2 | Dropdowns in 250ms: open dropdown menus and selects crisply around `250ms` with a firm `ease-out` curve | M |
| DSN-02.3 | Make exits shorter: exit animations must always be faster than entrances (`~0.6x-0.7x` of the entrance duration) | M |
| DSN-02.4 | Start popovers at 0.95 — not 0: popovers, modals, menus, and tooltips enter from `scale(0.95)` + opacity anchored to their trigger origin, never from `scale(0)` | H |
| DSN-02.5 | Squash & stretch: apply subtle elastic deformation only at key physical feedback or celebration moments (e.g., tactile confirmation or completed gesture), never gratuitously | L |
| DSN-02.6 | Anticipation: for prominent actions, use a brief pre-action compression (e.g., `scale(0.97)` on press) before releasing the action | M |
| DSN-02.7 | Follow-through: allow secondary elements to trail and settle a few milliseconds after the primary element for an organic feel | L |
| DSN-02.8 | Move in arcs: when moving elements between two distant points (dragged cards, spatial transitions), prefer natural curved trajectories over robotic straight lines | L |
| DSN-02.9 | Ease-in-out for moves: use `ease-in-out` curves for elements already visible on screen (reordering, sliding indicators, position changes) | M |
| DSN-02.10 | No bounce on everyday UI: zero playful overshoot/spring bounce on frequent controls (tabs, toggles, menus, everyday navigation); use critical damping or clean timing | H |
| DSN-02.11 | Pulse to confirm: confirm key actions (copy, save, match, submit) with an immediate subtle pulse on the triggering element | M |
| DSN-02.12 | Expand the same element: prioritize spatial continuity by expanding or morphing the same container/control in place instead of abruptly replacing it with a disconnected modal | M |
| DSN-02.13 | Crossfade icons with blur: when toggling icon states (copy -> check, menu -> close, sun -> moon), perform a fast crossfade with subtle blur (`2-4px`) and slight scale | L |
| DSN-02.14 | Rubber band past the edge: in draggable gestures or touch carousels, apply elastic resistance (rubber-banding) beyond bounds instead of a hard dead stop | L |
| DSN-02.15 | Reveal with masks: for key headlines or visuals, reveal content emerging from a mask (`overflow: hidden` or `clip-path`) instead of a flat opacity fade | L |
| DSN-02.16 | Stage the focus: guide attention in layers (brief choreography: primary focus first, secondary actions/details after) rather than dumping the entire screen at once | M |
| DSN-02.17 | Fitts's Law: place primary actions near the resting cursor or thumb zone and size them proportionally to their importance and frequency | H |
| DSN-02.18 | Hick's Law: reduce simultaneous options per step; group secondary filters into on-demand panels or sheets to speed up user decisions | M |
| DSN-02.19 | Doherty Threshold (< 400ms): every user interaction must produce visual feedback in under `400ms` (ideally `< 150ms` via optimistic or immediate state) | H |
| DSN-02.20 | Transversal motion floor: always respect `prefers-reduced-motion: reduce` (collapse spatial motion to gentle fades or instant state changes) and animate only compositor properties (`transform`, `opacity`) | C |
| DSN-02.21 | Motion by default: everything that appears, disappears, expands or changes state is animated (fade, collapse, expand, slide, crossfade): dialogs, menus, dropdowns, accordions, tabs, toasts, hovers, page changes. An instant jump needs a reason. Budget: `transform` and `opacity`, `60fps` on a mid-range phone, loops paused off screen; the one exception is the height of an accordion, because it must push what is below | H |
| DSN-02.22 | One driver per element: an element follows the scroll or the pointer, never both. Touch devices get no pointer parallax, and content people need to read is never tied to a tilt | M |
| DSN-02.23 | Connected parts share geometry: guides, connectors and labels derive from the same variables as the shape they point to, meet the center of its edge, and sit behind it; orbits and decorative lines never cross icons or text | M |
| DSN-02.24 | Anchor links move too: a near target scrolls smoothly; a far one, or one across a pinned scene, uses a short crossfade (`300-400ms`) instead of a jump or a long ride. Focus goes to the target, the back button behaves the same, and reduced motion jumps directly | H |
| DSN-02.25 | With a pinned scene at the top, the header stays transparent until the scene ends and gains its surface on the first normal section | M |
| DSN-02.26 | Live backgrounds (canvas, WebGL, video) never cost the first load: a CSS version with the same composition paints first; the drawing starts after `load`, compiles without blocking, and fades in. It targets `60fps` (on faster screens, every other frame is enough), pauses off screen and in hidden tabs, lowers its resolution when frames drop, and stays still with reduced motion or data saving | H |
| DSN-02.27 | Scroll drives only scenes that tell a story step by step. A demo or decorative effect (a scan beam, a glow, waves) runs as a loop while visible, with a rest between turns, and pauses off screen | M |
| DSN-02.28 | Large line art that never stops moving is drawn by the GPU (one WebGL fragment shader), not with animated SVG strokes under a mask or a 2D canvas: both can freeze the page on arrival. A still SVG with the same curves stays for reduced motion, no WebGL and no JavaScript | M |
| DSN-02.29 | Each theme or scene has its own small shader program. The first screen compiles only what it shows; costly extras arrive later with a fade, and the other theme compiles when the pointer or focus reaches the theme control | M |

## Detection

- Search CSS/TSX for `transition` or `@keyframes` animating `width`, `height`, `top`, `left`, `margin`, `padding`, or `box-shadow`.
- Search for `scale(0)` in popover/modal/tooltip entrance keyframes.
- Check spring configs on tabs/toggles/menus for `bounce > 0` or underdamped overshoot.
- Verify `@media (prefers-reduced-motion: reduce)` or framework reduced-motion hooks exist wherever spatial motion is defined.
- Check interactive triggers (save, copy, submit, filter) for feedback latency > `400ms` without immediate pending/optimistic feedback.

## Fix Recipes

- **Popover origin & scale**: set `transform-origin` to the trigger direction and animate `from { opacity: 0; transform: scale(0.95); } to { opacity: 1; transform: scale(1); }` in `~200-250ms ease-out`, with exit at `~150ms ease-in`.
- **Stagger cap**: compute `delay = Math.min(index, 7) * 35` ms so rows beyond index 7 appear together without delaying interaction.
- **Icon crossfade with blur**: layer outgoing and incoming icons in the same `relative` box; animate outgoing `opacity: 1 -> 0, filter: blur(0 -> 3px), scale(1 -> 0.9)` and incoming `opacity: 0 -> 1, filter: blur(3px -> 0), scale(0.9 -> 1)` over `150-180ms`.
- **Two themes, two programs**: share the geometry code as a string, draw the night program opaque and the day program over it with `blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)` during the change. Start the change only when the other program is ready, and start from the program that did load if the theme changed meanwhile.
- **Noise without seams**: rotate each octave of value noise; unrotated octaves show the grid as straight lines.
- **Shader start-up**: use `KHR_parallel_shader_compile` and poll `COMPLETION_STATUS_KHR`; asking for the link status early freezes the page for more than a second on Windows. Render at up to 2x and cap total pixels.
- **Reduced motion**: wrap spatial keyframes/transitions with `@media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: 0.01ms !important; transition-duration: 0.01ms !important; } }` or provide explicit opacity-only fallbacks.

## Verification

- **Pre-Delivery Self-Audit (Mandatory)**: before marking any UI task complete, audit all motion, micro-interactions, and ergonomic flows against `DSN-02.1` through `DSN-02.29` (plus `ui-ux-core` and `ui-anti-slop-audit`) and fix any violations immediately.
- Test with OS/browser `prefers-reduced-motion: reduce` enabled: all information and state changes remain clear without spatial movement.
- Verify 60fps compositor-only animations (`transform`, `opacity`) and `< 400ms` visual response on every action. Measure it as `TST-02.21` says.
- Force `WEBGL_lose_context` and restore it, and change the theme while the scene is still loading: no errors, and the right scene comes back.

## Anti-Patterns & Traps

- Animating `height: auto` or `margin-top` for accordions/dropdowns instead of `transform` or grid/clip-path compositor techniques.
- Bouncy spring physics on everyday navigation tabs, switches, or dropdown menus.
- Staggering 50 table rows at `50ms` each (`2.5s` wait before the bottom of the list appears).
- Pre-drawing hidden copies of later sections to warm up the GPU: it added code and gave no measurable gain. Measure before keeping such a trick.
- Popovers scaling up from `0` in the center instead of `0.95` from their trigger.

## Remediation Prompt

`prompts/remediation/45-ui-motion-ergonomics.md`
