---
name: ui-anti-slop-audit
description: Strict anti-AI-Design-Slop prohibitions (20 banned generic AI template patterns) and mandatory pre-delivery self-audit across all UI/UX, motion, ergonomics, and anti-slop rules. Read before designing, reviewing, or shipping any user interface, and run its pre-delivery audit before completing any UI task.
metadata:
  kind: guardrail
  pack: design
---

# UI Anti-Slop & Mandatory Pre-Delivery Audit

## Purpose & Scope

Blocks the 20 most common generic AI-generated template clichés ("AI Design Slop") by default and enforces a mandatory pre-delivery self-audit across all UI/UX foundations (`ui-ux-core`), motion/ergonomics (`ui-motion-ergonomics`), and anti-slop rules before any screen or component is declared finished. Any banned pattern is allowed only when the target project's brand brief explicitly requests it with a functional justification.

## Applies When

Every UI creation, redesign, landing page, SaaS screen, dashboard, or component polish task—especially before concluding work and presenting the result to the user.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-03.1 | No excessive decorative tags & pills filling cards and headings | H |
| DSN-03.2 | No excessive italics in headlines or isolated words for faux style | M |
| DSN-03.3 | No Instrument Serif (or cliché editorial serif headings pasted by default on SaaS) | M |
| DSN-03.4 | No exaggerated negative kerning/letter-spacing that crushes glyphs and hurts legibility | M |
| DSN-03.5 | No over-the-top detailed UI (fake widgets, decorative chrome competing with real content) | H |
| DSN-03.6 | No overusing dividers (`<hr>` or hairline borders between every block instead of clean spacing) | M |
| DSN-03.7 | No inconsistent color shades & arbitrary accent opacities instead of a fixed semantic palette | H |
| DSN-03.8 | No wrapping every card and box in visible borders when surface contrast and whitespace suffice | M |
| DSN-03.9 | No overly detailed, unreadable diagrams instead of clear, focused visuals | M |
| DSN-03.10 | No verbose, redundant marketing copy repeating what the headline already stated | M |
| DSN-03.11 | No fake code breadcrumbs or terminal path aesthetics (`// 01 / home / ...`) in non-developer products | H |
| DSN-03.12 | No decorative section numbering (`01.`, `02.`, `03.`) on every landing section without real purpose | M |
| DSN-03.13 | No repetitive eyebrow labels stacked above every `<h1>` and `<h2>` | M |
| DSN-03.14 | No dithering or retro noise/grain textures applied without brand coherence | L |
| DSN-03.15 | No decorative ASCII images or ASCII art in product interfaces | M |
| DSN-03.16 | No forced or inconsistent squircles outside a unified, native border-radius scale | L |
| DSN-03.17 | No excessive monospace fonts in subtitles, buttons, or body copy when not displaying code or technical data | M |
| DSN-03.18 | No ALL CAPS subtitles or labels with wide tracking scattered across the interface | M |
| DSN-03.19 | No default generic gradient backgrounds, mesh gradients, or neon-glow buttons | H |
| DSN-03.20 | No unnecessary trailing periods in `<h1>`, `<h2>`, or card titles | L |
| DSN-03.21 | Mandatory Pre-Delivery Self-Audit: before finishing any screen or component, audit your own code against Sections 1-4 (`ui-ux-core`, `ui-motion-ergonomics`, `ui-anti-slop-audit`) and fix all violations without waiting for user feedback | C |
| DSN-03.22 | Premium finish pass on every section touched: alignment, spacing rhythm, states (hover, focus, active, disabled, empty, loading, error), motion, both themes and mobile are reviewed in the rendered page, not only in the code, before the section is called done | H |
| DSN-03.23 | No generic or AI-generated photos standing in for a product, interface or result: use a real capture inside a device frame with visible margin, or a CSS skeleton with a shimmer | H |
| DSN-03.24 | No hard cut between sections of very different tone: blend the start of the new section with an eased gradient of several stops through intermediate brand tones, inside its own padding and without adding an empty band | M |
| DSN-03.25 | Provenance record: every shipped image has its origin and license written down. AI-generated images carry detectable marks (SynthID, C2PA) and are never scrubbed: replace them with captures, own photos or drawings in CSS, SVG or WebGL, or declare them | H |

## Detection

- Scan JSX/HTML/CSS for `font-serif` / `Instrument Serif`, `font-mono` on non-code elements, `uppercase tracking-`, `italic` inside headings, `<hr>` overuse, `border` on every card, and `bg-gradient-` / `mesh` / neon `box-shadow`.
- Scan copy for `01.`, `// `, trailing periods in `<h1>`/`<h2>`/`<h3>`, repetitive eyebrow spans above headings, and multi-sentence hero filler.
- Run the full pre-delivery checklist in `references/pre-delivery-checklist.md` against the rendered UI and diff.

## Fix Recipes

- Replace decorative borders and `<hr>` dividers with consistent spacing tokens and subtle surface contrast.
- Replace arbitrary accent opacities (`accent/15`, `accent/25`, `accent/40`) with a minimal semantic token set (`surface`, `surface-elevated`, `accent`, `accent-subtle`).
- Strip decorative pills, fake terminal breadcrumbs, `01.` section numbers, repetitive eyebrows, and trailing periods from titles.
- Replace generic mesh/gradient backgrounds with clean solid or purposefully art-directed surfaces defined in `DESIGN.md`.

## Verification

- Execute `references/pre-delivery-checklist.md` item by item before concluding any UI task.
- Confirm zero unapproved AI Design Slop signals remain in DOM, styles, or copy, and every violation from Sections 1-4 is resolved prior to handoff.

## Anti-Patterns & Traps

- Waiting for the user to say "this looks AI-generated" before auditing for slop.
- Treating anti-slop as a reason to strip functional badges (e.g., real status indicators) rather than decorative clutter.
- Blending multiple design skills without running the conflict hierarchy (`DESIGN.md` > Internal UI/UX Standard > `impeccable` > `emil-design-eng` > `frontend-design` / `design-taste-frontend` / `ui-ux-pro-max` > `web-design-guidelines`).

## Remediation Prompt

`prompts/remediation/46-ui-anti-slop-audit.md`
