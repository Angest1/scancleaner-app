---
name: ui-ux-core
description: Mandatory technical UI/UX foundations for any interface - disable-on-submit, 44x44px hit areas, zero-flash theme script, explicit image aspect ratios (CLS = 0), Enter-to-submit, scroll-margin-top, validate-on-blur, accessible inline error/empty/loading states, toast pause on hover/focus, Open Graph 1200x630 metadata, and mandatory pre-delivery self-audit. Read before building or modifying any UI component, form, page, or layout.
metadata:
  kind: guardrail
  pack: design
---

# UI/UX Core Technical Foundations

## Purpose & Scope

Enforces the non-negotiable technical baseline for every web, desktop, or mobile interface built or modified with this library. These controls prevent duplicate submissions, layout shifts, theme flashes, unreachable touch targets, broken keyboard flows, and missing social previews. All controls apply by default and require a pre-delivery self-audit before any UI task is marked complete.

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
| DSN-01.12 | Header at the top: on pages that open with a hero, the site header is transparent at scroll 0 and gains its surface (translucent background, blur, hairline) after about `16px`, in about `300ms`. It returns to transparent at the top, takes the tone of the section behind it, and keeps its text at AA contrast in both states | M |
| DSN-01.13 | URL fields accept what people type: `example.com`, `www.example.com` and `https://example.com` all work, in public forms and in admin panels. Use `type="text" inputmode="url"`, never `type="url"`, and complete the scheme in one shared server function that still rejects other schemes, credentials and disallowed hosts | H |
| DSN-01.14 | No native-looking dropdowns: every select uses the project's own listbox, styled with its tokens, with full keyboard support (arrows, Home, End, type-ahead, Enter, Escape, Tab), drawn in the top layer so no container clips it, and with a real `<select>` as form value and no-JS fallback | H |
| DSN-01.15 | One focus ring: a control never shows two (outline plus shadow, or parent plus child). Mouse and touch clicks leave no ring on buttons and links, headings focused by script show none, and keyboard navigation always shows it | H |
| DSN-01.16 | Own scrollbar: each project styles its scrollbar with its tokens, thumb only, with no visible track. Opening a modal, menu or drawer, or a page growing past the viewport, never shifts the layout sideways | M |
| DSN-01.17 | Sidebars fit: a full-height sidebar shows every item without its own scrollbar at `1366x650` and above. Compact rows and gaps first; group items only when compacting is not enough; touch layouts keep `44px` rows | H |
| DSN-01.18 | Pinned scenes survive the mobile browser bar: the pinned layer covers `100lvh`, its content sits in a centered `100svh` box, and neither the layout mode nor the measurements depend on `innerHeight` or a `min-height` media query that changes when the bar hides | H |
| DSN-01.19 | Progress people can read: counters of a running task change while it runs, only with real values, and stay visible and explained in the result | M |
| DSN-01.20 | One tone, all its colors: an area that forces a tone (a dark hero, a light card) switches every color together through `color-scheme` plus tokens, never only background and text. Contrast is measured with its menus, dropdowns and panels open, in each tone | H |
| DSN-01.21 | Skeletons with the real shape: every wait over `150ms` (page change, partial update, image) shows a shimmer skeleton whose blocks match the position and size of the real content, within `4px`, taken from the rendered view instead of guessed. Below `150ms` nothing shows, and no wait is ever added to display one. A check compares skeletons with the views and fails when they drift | H |
| DSN-01.22 | Branded loading screen: each project has its own, with its mark and a thin bar. It shows once per session, for `500ms` at most, leaves by itself with CSS even if scripts fail, does not delay loading, and is skipped with reduced motion | M |
| DSN-01.23 | Both themes differ from the first screen: hero, header and background scene have a light and a dark version, and the change crossfades | M |
| DSN-01.24 | Tables on narrow layouts: below about `1000px` each row becomes a card with a title and label-value pairs; words, amounts and dates never break in the middle | H |
| DSN-01.25 | Landing rhythm: `96-120px` between sections on desktop and `56-64px` on mobile, from one variable; a decorative band never adds empty height on top of it | M |
| DSN-01.26 | A featured card, with its heading and controls, fits in one screen at `1366x650` under the header | M |
| DSN-01.27 | Admin views use the available width: figures share one row when they fit, forms and results sit side by side, and every view uses the same cards and tabs | M |
| DSN-01.28 | Real proof near the first action: the first screen shows real published work or clients (logos linked to the portfolio), read from the same source as the portfolio, never invented and never covered by floating buttons. Logos of different shapes keep their proportion and stay legible in both themes, on a light plate if needed | M |

## Detection

- Forms: inspect `<form>` and submit buttons for `disabled={isSubmitting}` / loading indicator and native `onSubmit` handling (not click-only handlers on `<div>` or `<button type="button">`).
- Hit areas: audit icon buttons, close buttons, links, and checkboxes for computed box >= `44x44px`.
- Theme flash: check `<head>` for a synchronous inline theme-resolution script before stylesheets/body render.
- CLS / aspect ratios: search `<img>`, `<video>`, `<picture>`, and media wrappers for missing `width`/`height` or `aspect-ratio`.
- Anchor scrolling: inspect `[id]` headings/sections when a `position: sticky` or `position: fixed` header exists.
- Validation & errors: check inputs for `onChange` eager error display, missing `aria-invalid` / `aria-describedby`, or missing empty/loading states.
- Toasts: inspect timer logic for `onMouseEnter`/`onMouseLeave` and `onFocus`/`onBlur` pause/resume handlers.
- Overlaps on scroll: `node .agents/skills/ui-ux-core/scripts/scroll-overlap-audit.mjs --url <page> --out <dir> --width 390 --height 844 --theme dark` (passive: loads and scrolls only; exit code 1 when a step has problems; screenshots and `overlaps.json` in `--out`).
- Header: compare the header's background at scroll 0 and at 100px on every page with a hero.
- URL fields: search `type="url"` and server validators that need `://`; submit a bare domain end to end.
- Dropdowns and scrollbars: search `<select` without the project's listbox, and compare `document.documentElement.clientWidth` before and after opening a dialog.
- Focus: click a button, submit with Enter, then press Tab; read `outline` and `box-shadow` of `document.activeElement` each time.
- Sidebar: `scrollHeight - clientHeight` is 0 at `1366x650`.
- Pinned scenes: search `innerHeight`, `min-height` media queries and `100vh`/`100svh` in sticky or fixed scenes; emulators do not show the browser bar, so confirm on a real phone.
- Tone: open the theme selector, menus and dropdowns over each area and measure text against its real background.
- Skeletons: throttle the network, click every kind of link, and compare the skeleton with the loaded view.
- Metadata: check `<head>` / metadata exports for `og:title`, `og:description`, `og:image` (`1200x630`), and `twitter:card`.

## Fix Recipes

- **Submit lock**: use `<form onSubmit={...}>` with `<button type="submit" disabled={isSubmitting}>` and an accessible spinner/label; re-enable only on error or completion.
- **Hit area expansion**: keep the visual icon at `16-24px` and add `min-w-[44px] min-h-[44px]` or a `::before` / `::after` pseudo-element with `inset: -10px` (or equivalent padding).
- **Blocking theme script**: place a tiny synchronous `<script>` in `<head>` that reads `localStorage` / `matchMedia('(prefers-color-scheme: dark)')` and sets `document.documentElement.dataset.theme` or `.classList` before CSS paints.
- **Scroll margin**: set `scroll-margin-top: calc(var(--header-height, 64px) + 16px)` on `[id]` or `h1[id], h2[id], h3[id], section[id]`.
- **Header surface**: draw the surface in a `::before` with `opacity` transitioned by a class set at `scrollY > 16`. A `backdrop-filter` on the header itself becomes the containing block of a fixed mobile menu inside it.
- **Focus modality**: a blocking script sets `data-keyboard` on `<html>` on Tab and arrow keys and removes it on `pointerdown`; CSS hides the ring of non-text controls only while that attribute is missing. Without JavaScript, `:focus-visible` still works.
- **Scrollbar**: on fine pointers, hide the native bar and draw a draggable overlay thumb that takes no width; on touch keep the native one; otherwise use `scrollbar-width: thin`, a transparent track and `scrollbar-gutter: stable`.
- **Sidebar rows**: `--row: clamp(30px, calc((100dvh - <fixed parts>) / <items>), 44px)` as the `min-height` of each link.
- **Pinned scene**: `.stage { height: 100lvh }`, `.stage > section { height: 100svh; top: calc((100lvh - 100svh) / 2) }`; ignore `resize` events that change neither the width nor the `svh` height.
- **Skeleton from the view**: walk the rendered area and store only boxes (type, x, y, width, height, radius): surfaces, one box per text line from `Range.getClientRects()`, and controls or media. Draw them as absolute blocks with one light band moved by `transform`. Use the boxes from the last visit, or a generated file for the first one. In a multi-page site, start a `150ms` timer on click or submit and restore on `pageshow` from the back/forward cache, on Escape and on downloads.
- **Partial update**: keep the current boxes, hide the content with `visibility: hidden` and draw the skeleton on top; polling requests show none.
- **Loading screen**: a blocking script sets an attribute on the first page of the session (`sessionStorage`); CSS alone shows, animates and removes the screen.
- **Two-tone area**: write its tokens with `light-dark()` and let `color-scheme` decide.
- **Toast pause**: track remaining milliseconds; on `mouseenter` or `focusin` clear the timeout and record remaining time; on `mouseleave` and `focusout` (when focus leaves the toast) restart the timeout with the remaining time.

## Verification

- **Pre-Delivery Self-Audit (Mandatory)**: before marking any screen or component complete, audit your own code against `DSN-01.1` through `DSN-01.28` (plus `ui-motion-ergonomics` and `ui-anti-slop-audit`) and fix every violation without waiting for user feedback.
- Verify keyboard-only form submission (`Tab` through fields, `Enter` to submit, double-Enter / double-click blocked).
- Verify `CLS = 0` on image load, zero theme flash on hard reload, and `44x44px` hit areas in rendered DOM.

## Anti-Patterns & Traps

- Using `<div onClick={submit}>` instead of `<form onSubmit>` + `<button type="submit">`, which breaks `Enter` to submit.
- Showing red error text on the first typed character of an email or password before the user finishes typing.
- Using `placeholder` text as the only label or hiding error messages in a disappearing toast instead of inline `aria-describedby`.
- Forgetting `focus-within` when pausing timed toasts, causing keyboard users to lose notifications mid-read.

## Remediation Prompt

`prompts/remediation/44-ui-ux-core.md`
