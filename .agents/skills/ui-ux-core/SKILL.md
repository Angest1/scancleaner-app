---
name: ui-ux-core
description: Mandatory technical UI/UX foundations for any interface - disable-on-submit, 44x44px hit areas, zero-flash theme script, explicit image aspect ratios (CLS = 0), Enter-to-submit, scroll-margin-top, validate-on-blur, accessible inline error/empty/loading states, toast pause on hover/focus, Open Graph 1200x630 metadata, and mandatory pre-delivery self-audit. Read before building or modifying any UI component, form, page, or layout.
metadata:
  kind: guardrail
  pack: design
---

# UI/UX Core Technical Foundations

## Purpose & Scope

Enforces the non-negotiable technical baseline for every web, desktop, or mobile interface built or modified with this library. These 10 controls prevent duplicate submissions, layout shifts, theme flashes, unreachable touch targets, broken keyboard flows, and missing social previews. All controls apply by default and require a pre-delivery self-audit before any UI task is marked complete.

## Applies When

Every UI task: forms, buttons, interactive icons, theme toggles, images/media, headings with anchors, validation, toast notifications, page `<head>` metadata, and empty/loading/error states.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-01.1 | Disable on submit: immediately disable the submit button and show a loading state when a form submits to prevent duplicate submissions or double navigation | H |
| DSN-01.2 | Bigger hit areas (Fitts's Law): every touch or click target measures at least `44x44px` using padding or expanded pseudo-elements when the visual icon is smaller | H |
| DSN-01.3 | No theme flash: when light/dark mode exists, resolve and apply the theme via a minimal blocking `<script>` in `<head>` before first paint | H |
| DSN-01.4 | Image aspect ratios: always declare explicit `aspect-ratio` or `width` and `height` on images and media containers so `CLS = 0` | H |
| DSN-01.5 | Enter to submit: every form submits on `Enter` from text inputs and chains focus logically with `Tab` | H |
| DSN-01.6 | Scroll margin: apply `scroll-margin-top` to all headings and sections with anchor `#id`s so sticky or fixed navigation never covers them | M |
| DSN-01.7 | Validate on blur: validate fields on `onBlur` or `onSubmit`, never aggressively on every keystroke while typing; clear the error as soon as the value becomes valid | M |
| DSN-01.8 | Error states: design inline, specific, accessible error states (`aria-invalid`, `aria-describedby`, persistent message beside the field) alongside real empty and loading states | H |
| DSN-01.9 | Pause toasts on hover: any timed toast notification must pause its countdown on `hover` and `focus-within`, and resume when leaving | M |
| DSN-01.10 | Open Graph images: include complete Open Graph metadata (`og:title`, `og:description`, `og:image` at `1200x630`, and `twitter:card`) on public pages | M |
| DSN-01.11 | Visual work closes only after a scroll-overlap audit of every changed page at 360, 390, 414 and 1440 px in every theme, run by the reviewer (not only the agent that built it), plus a review of the full contact sheet of step screenshots. The audit ignores pairs in different fixed or sticky layers and measures inline text by its line boxes; every remaining overlap or sideways overflow is fixed or justified. Pages behind a login are audited with a local test session passed as `--cookie name=value` or `AUDIT_COOKIE`, never skipped | H |

## Detection

- Forms: inspect `<form>` and submit buttons for `disabled={isSubmitting}` / loading indicator and native `onSubmit` handling (not click-only handlers on `<div>` or `<button type="button">`).
- Hit areas: audit icon buttons, close buttons, links, and checkboxes for computed box >= `44x44px`.
- Theme flash: check `<head>` for a synchronous inline theme-resolution script before stylesheets/body render.
- CLS / aspect ratios: search `<img>`, `<video>`, `<picture>`, and media wrappers for missing `width`/`height` or `aspect-ratio`.
- Anchor scrolling: inspect `[id]` headings/sections when a `position: sticky` or `position: fixed` header exists.
- Validation & errors: check inputs for `onChange` eager error display, missing `aria-invalid` / `aria-describedby`, or missing empty/loading states.
- Toasts: inspect timer logic for `onMouseEnter`/`onMouseLeave` and `onFocus`/`onBlur` pause/resume handlers.
- Overlaps on scroll: `node .agents/skills/ui-ux-core/scripts/scroll-overlap-audit.mjs --url <page> --out <dir> --width 390 --height 844 --theme dark` (passive: loads and scrolls only; exit code 1 when a step has problems; screenshots and `overlaps.json` in `--out`).
- Metadata: check `<head>` / metadata exports for `og:title`, `og:description`, `og:image` (`1200x630`), and `twitter:card`.

## Fix Recipes

- **Submit lock**: use `<form onSubmit={...}>` with `<button type="submit" disabled={isSubmitting}>` and an accessible spinner/label; re-enable only on error or completion.
- **Hit area expansion**: keep the visual icon at `16-24px` and add `min-w-[44px] min-h-[44px]` or a `::before` / `::after` pseudo-element with `inset: -10px` (or equivalent padding).
- **Blocking theme script**: place a tiny synchronous `<script>` in `<head>` that reads `localStorage` / `matchMedia('(prefers-color-scheme: dark)')` and sets `document.documentElement.dataset.theme` or `.classList` before CSS paints.
- **Scroll margin**: set `scroll-margin-top: calc(var(--header-height, 64px) + 16px)` on `[id]` or `h1[id], h2[id], h3[id], section[id]`.
- **Toast pause**: track remaining milliseconds; on `mouseenter` or `focusin` clear the timeout and record remaining time; on `mouseleave` and `focusout` (when focus leaves the toast) restart the timeout with the remaining time.

## Verification

- **Pre-Delivery Self-Audit (Mandatory)**: before marking any screen or component complete, audit your own code against `DSN-01.1` through `DSN-01.10` (plus `ui-motion-ergonomics` and `ui-anti-slop-audit`) and fix every violation without waiting for user feedback.
- Verify keyboard-only form submission (`Tab` through fields, `Enter` to submit, double-Enter / double-click blocked).
- Verify `CLS = 0` on image load, zero theme flash on hard reload, and `44x44px` hit areas in rendered DOM.

## Anti-Patterns & Traps

- Using `<div onClick={submit}>` instead of `<form onSubmit>` + `<button type="submit">`, which breaks `Enter` to submit.
- Showing red error text on the first typed character of an email or password before the user finishes typing.
- Using `placeholder` text as the only label or hiding error messages in a disappearing toast instead of inline `aria-describedby`.
- Forgetting `focus-within` when pausing timed toasts, causing keyboard users to lose notifications mid-read.

## Remediation Prompt

`prompts/remediation/44-ui-ux-core.md`
