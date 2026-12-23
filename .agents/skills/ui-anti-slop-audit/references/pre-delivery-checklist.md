# Pre-Delivery UI/UX Self-Audit Checklist

Run this checklist before marking any screen, page, or component complete. Fix every failure before responding to the user.

## 1. Technical Foundations (`ui-ux-core`)
- [ ] **Disable on submit**: Submit buttons disable immediately with loading state on form submit.
- [ ] **Bigger hit areas**: All touch/click targets are at least `44x44px`.
- [ ] **No theme flash**: Blocking `<script>` in `<head>` resolves theme before first paint (if dark/light mode exists).
- [ ] **Image aspect ratios**: Explicit `aspect-ratio` or `width`/`height` on all images/media (`CLS = 0`).
- [ ] **Enter to submit**: Forms submit on `Enter` from text inputs and have logical `Tab` order.
- [ ] **Scroll margin**: `scroll-margin-top` applied to `#id` headings/sections under sticky/fixed nav.
- [ ] **Validate on blur**: Validation runs on `onBlur`/`onSubmit` (not aggressively per keystroke) and clears when valid.
- [ ] **Error states**: Inline, specific, accessible (`aria-invalid`, `aria-describedby`) plus real empty and loading states.
- [ ] **Pause toasts on hover**: Timed toasts pause on `hover` and `focus-within`, resuming on leave.
- [ ] **Open Graph images**: `og:title`, `og:description`, `og:image` (`1200x630`), `twitter:card` on public pages.
- [ ] **Header at the top**: Transparent at scroll 0 on hero pages, own surface after `~16px`.
- [ ] **URL fields**: A bare domain (`example.com`) works end to end; no `type="url"`.
- [ ] **Own dropdowns**: No native-looking selects; full keyboard support and a real `<select>` as fallback.
- [ ] **One focus ring**: None after a click, always one after Tab, never two.
- [ ] **Own scrollbar**: Thumb only; opening a dialog or menu does not move the page.
- [ ] **Sidebars fit**: No scrollbar in the sidebar at `1366x650`.
- [ ] **Mobile browser bar**: Pinned scenes cover `100lvh`, keep content in `100svh` and ignore `innerHeight`.
- [ ] **Readable progress**: Live counters change with real values and stay in the result.

## 2. Motion & Ergonomics (`ui-motion-ergonomics`)
- [ ] **Transversal rule**: `prefers-reduced-motion: reduce` collapses spatial motion; only `transform` and `opacity` are animated.
- [ ] **Stagger list rows**: `30-40ms` per index, capped at `~8` items.
- [ ] **Dropdowns in 250ms**: Firm `ease-out` around `250ms`.
- [ ] **Make exits shorter**: Exit duration is `~0.6x-0.7x` of entrance duration.
- [ ] **Start popovers at 0.95 — not 0**: Origin-anchored `scale(0.95)` + opacity, never `scale(0)`.
- [ ] **Squash & stretch**: Reserved only for key physical/celebration moments.
- [ ] **Anticipation**: Subtle pre-compression (e.g. `scale(0.97)`) on prominent press actions where appropriate.
- [ ] **Follow-through**: Secondary elements settle milliseconds after primary where appropriate.
- [ ] **Move in arcs**: Curved trajectories for distant spatial moves.
- [ ] **Ease-in-out for moves**: `ease-in-out` for elements already visible on screen.
- [ ] **No bounce on everyday UI**: Zero spring overshoot on tabs, toggles, menus, and everyday navigation.
- [ ] **Pulse to confirm**: Immediate subtle pulse on key action triggers (copy, save, match, submit).
- [ ] **Expand the same element**: In-place expansion/morphing over disconnected modal swaps.
- [ ] **Crossfade icons with blur**: `2-4px` blur + subtle scale on icon state toggles.
- [ ] **Rubber band past the edge**: Elastic resistance at bounds of draggable/touch carousels.
- [ ] **Reveal with masks**: `overflow: hidden` / `clip-path` reveals for key headlines/visuals.
- [ ] **Stage the focus**: Brief layered choreography (primary first, secondary after).
- [ ] **Fitts's Law**: Primary actions near resting cursor/thumb and sized to importance/frequency.
- [ ] **Hick's Law**: Minimal simultaneous choices; secondary filters in panels/sheets.
- [ ] **Doherty Threshold (< 400ms)**: Visual feedback under `400ms` (ideally `< 150ms` optimistic/immediate).
- [ ] **Motion by default**: Everything that appears, disappears, expands or changes state is animated within budget.
- [ ] **One driver per element**: Scroll or pointer, never both.
- [ ] **Connected parts**: Guides meet the edge they point to and sit behind it.

## 3. Anti-AI-Design-Slop (`ui-anti-slop-audit`)
Unless explicitly justified by the project's brand brief, confirm NONE of these 20 patterns appear:
1. Excessive decorative tags & pills
2. Excessive italics in headings/words
3. Instrument Serif (or cliché editorial serif headings on SaaS)
4. Exaggerated negative kerning hurting legibility
5. Over-the-top detailed fake UI / decorative chrome
6. Overusing `<hr>` or hairline dividers instead of whitespace
7. Inconsistent color shades & arbitrary accent opacities
8. Visible borders around every card/box when surface contrast suffices
9. Overly detailed, unreadable diagrams
10. Verbose, redundant marketing copy
11. Fake code breadcrumbs / terminal paths in non-code products
12. Decorative section numbering (`01.`, `02.`, `03.`)
13. Repetitive eyebrows above every heading
14. Incoherent dithering / retro noise textures
15. Decorative ASCII art / images
16. Forced or inconsistent squircles
17. Excessive monospace fonts on non-code copy/buttons
18. ALL CAPS subtitles with wide tracking everywhere
19. Default generic gradient / mesh backgrounds or neon-glow buttons
20. Unnecessary periods at the end of `<h1>`, `<h2>`, or card titles

Finish pass on every section touched:
- [ ] Alignment, rhythm, states, motion, both themes and mobile reviewed in the rendered page.
- [ ] No stand-in AI photos: real captures in a device frame, or a CSS skeleton.
- [ ] Every image has a recorded origin; none is an undeclared AI image.
- [ ] Skeletons match the real view, and the loading screen shows once per session.
- [ ] Light and dark differ from the first screen; menus and dropdowns pass AA open, in both.
- [ ] No hard cut between sections of very different tone.
