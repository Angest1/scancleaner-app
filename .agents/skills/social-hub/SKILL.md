---
name: social-hub
description: Standard floating contact and social hub for public sites - a vertical stack of round-cornered brand-colored icon buttons fixed at the bottom-right (WhatsApp, Instagram, LinkedIn, Facebook, TikTok, phone, email), safe-area aware, staggered entrance, 44px targets, accessible names, contrast-safe brand colors, channels hidden when unconfigured, no third-party widget scripts, never covering content, consent banners, or an open mobile menu. Read before adding, replacing, or reviewing any floating WhatsApp button, contact bubble, or social links dock.
metadata:
  kind: guardrail
  pack: design
---

# Floating Social & Contact Hub

## Purpose & Scope

Small businesses want their chat and social channels one tap away on every page. The usual implementations are third-party "chat widget" scripts that track visitors before consent, a single green bubble that covers the cookie banner or the last line of content, icons without accessible names, and white logos on brand colors that fail contrast. This skill fixes one pattern for every project: a vertical dock of plain links at the bottom-right, styled per brand, accessible, configurable, and free of third-party code.

## Applies When

A public site shows direct contact or social channels (chat apps, social networks, phone, email) outside the main navigation.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-05.1 | The hub is an `<aside>` (or `<nav>`) with an `aria-label` such as "Canales de contacto y redes sociales", containing one plain `<a>` per channel | M |
| DSN-05.2 | Every item has an accessible name with the channel and action ("Escríbenos por WhatsApp", "Instagram de <brand>"); external links that open a new tab say so in that name and use `rel="noopener noreferrer"` | H |
| DSN-05.3 | Each item is at least 44x44 px, with at least 8 px between items | H |
| DSN-05.4 | The dock is `position: fixed` at the bottom-right, offset by `env(safe-area-inset-right)` and `env(safe-area-inset-bottom)`, stacked vertically in a stable order (chat first, then social, then phone/email) | M |
| DSN-05.5 | Icons are self-hosted SVGs (licensed, e.g. Simple Icons CC0) with `aria-hidden="true"`; no icon fonts, CDNs, or remote images | H |
| DSN-05.6 | No third-party chat or social widget script, iframe, or pixel is loaded; the hub sends nothing until the visitor clicks a link | C |
| DSN-05.7 | Icon-to-background contrast is at least 3:1 (WCAG 1.4.11); use the darker brand tone when the official color fails (e.g. WhatsApp `#128C7E` or `#1DA851` instead of `#25D366` behind a white glyph) | H |
| DSN-05.8 | A channel without a configured value is not rendered; with no channels the hub is not rendered at all | M |
| DSN-05.9 | Channel URLs come from server configuration, are validated (`https://`, host on an allowlist per channel, `wa.me/<digits>`, `mailto:` / `tel:` formats) and are escaped by the template engine | H |
| DSN-05.10 | The hub never covers essential content: it sits above a consent banner (offset by `--consent-h`), hides while the mobile menu or a modal is open, and the page reserves bottom or right space where its last element would be hidden | M |
| DSN-05.11 | The entrance is a staggered slide-in with an ease-out curve, about 80-120 ms apart, played once per page load; hover/focus nudges the item 4 px left; no overshoot, pulsing, or looping attention animations | M |
| DSN-05.12 | `prefers-reduced-motion: reduce` removes the entrance and hover movement | H |
| DSN-05.13 | Visible focus ring that contrasts with both the item color and the page behind it | H |
| DSN-05.14 | A prefilled chat message contains no personal data and no tracking parameters (only fixed copy or a public reference code) | H |
| DSN-05.15 | The hub is shown only on public pages: not on admin panels, login, checkout steps where it would compete with the primary action, or print (`@media print { display: none }`) | L |
| DSN-05.16 | The hub never flickers while scrolling: if it hides over content, it hides in one continuous stretch of the page, with a short fade, and comes back once. A full scroll changes its state twice at most, at every width | M |

## Detection

1. `rg -n "wa\.me|whatsapp|instagram\.com|linkedin\.com|facebook\.com|tiktok\.com|social-hub" --glob '!node_modules'` to find every hub or floating button.
2. `rg -n "<script[^>]+(whatsapp|elfsight|tidio|getbutton|crisp|tawk|wati)" ` and network logs on first load: no third-party request before a click (DSN-05.6).
3. Accessibility tree: each item has a name naming the channel; no item is named only "link" or by its URL (DSN-05.2).
4. Measure item size and gaps at 390 px (DSN-05.3); compute glyph/background contrast for each brand color (DSN-05.7).
5. Open the mobile menu, the consent banner and any modal: the hub must not overlap them (DSN-05.10). Scroll to the page end: the last line of content must be readable.
6. Clear one channel in configuration: its item disappears; clear all: no `<aside>` in the HTML (DSN-05.8).
7. Emulate reduced motion; visit an admin or login page; print preview (DSN-05.12, DSN-05.15).
8. Scroll the whole page in small steps at 360, 390, 768, 1024, 1366x650, 1440 and 1920 px and log each time the hub shows or hides: two changes at most (DSN-05.16).

## Fix Recipes

### Markup (server-rendered; the template only loops over configured channels)

```html
<aside class="social-hub" aria-label="Canales de contacto y redes sociales">
  <a class="social-hub__item social-hub__item--whatsapp" href="https://wa.me/56900000000?text=Hola%2C%20quiero%20cotizar"
     target="_blank" rel="noopener noreferrer" aria-label="Escríbenos por WhatsApp (se abre en otra pestaña)">
    <svg class="social-hub__icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><use href="/assets/img/canales.svg#whatsapp"/></svg>
  </a>
  <a class="social-hub__item social-hub__item--instagram" href="https://www.instagram.com/marca"
     target="_blank" rel="noopener noreferrer" aria-label="Instagram de Marca (se abre en otra pestaña)">…</a>
  <a class="social-hub__item social-hub__item--email" href="mailto:contacto@marca.cl" aria-label="Escríbenos un correo">…</a>
</aside>
```

### Styles

```css
.social-hub { position: fixed; z-index: 40; display: flex; flex-direction: column; gap: .625rem;
  right: calc(1rem + env(safe-area-inset-right, 0px));
  bottom: calc(1rem + env(safe-area-inset-bottom, 0px) + var(--consent-h, 0px)); }
.social-hub__item { display: grid; place-items: center; width: 44px; height: 44px; border-radius: .875rem;
  color: #fff; box-shadow: 0 6px 16px -6px rgb(0 0 0 / .35);
  transition: transform .2s ease-out;
  animation: social-hub-in .6s cubic-bezier(.22,1,.36,1) var(--hub-delay, .6s) backwards; }
.social-hub__item:nth-child(2) { --hub-delay: .7s; }
.social-hub__item:nth-child(3) { --hub-delay: .8s; }
.social-hub__item:nth-child(4) { --hub-delay: .9s; }
.social-hub__item:hover, .social-hub__item:focus-visible { transform: translateX(-4px); }
.social-hub__item:focus-visible { outline: 3px solid var(--color-focus, #2339F0); outline-offset: 3px;
  box-shadow: 0 0 0 2px #fff; }
.social-hub__icon { width: 22px; height: 22px; fill: currentColor; }
.social-hub__item--whatsapp  { background: #128C7E; }                       /* 4.1:1 with white */
.social-hub__item--instagram { background: linear-gradient(135deg, #C13584, #833AB4); } /* >= 5:1 */
.social-hub__item--linkedin  { background: #0A66C2; }                       /* 5.7:1 */
.social-hub__item--facebook  { background: #1877F2; }
.social-hub__item--tiktok    { background: #000; }
.social-hub__item--email, .social-hub__item--phone { background: var(--color-ink, #0F1013); }
@keyframes social-hub-in { from { opacity: 0; transform: translateX(24px); } to { opacity: 1; transform: none; } }
html.nav-open .social-hub, html.modal-open .social-hub { visibility: hidden; }
@media (prefers-reduced-motion: reduce) {
  .social-hub__item { animation: none; transition: none; }
  .social-hub__item:hover, .social-hub__item:focus-visible { transform: none; }
}
@media print { .social-hub { display: none; } }
/* Reserve space so the dock never hides the last content line on small screens. */
@media (max-width: 639.98px) { body:has(.social-hub) { padding-bottom: 4.5rem; } }
```

### Server configuration

- Store channel values in configuration (environment or an admin settings table), never hard-coded in templates.
- Validate on save: `https://` only; host allowlist per channel (`instagram.com`, `www.instagram.com`; `linkedin.com`, `www.linkedin.com`; `facebook.com`; `tiktok.com`); chat as `wa.me/<country code + digits>`; email with a strict address check. Reject anything else with a field error.
- Build `wa.me` links server-side with `encodeURIComponent`/URL builders; the prefilled text is fixed copy or a public reference code.

### React / Next.js

Render the same `<aside>` from a server component with the configured channels; no client JavaScript is needed (the entrance is CSS).

## Verification

- HTML of a public page: one `<aside>` with only configured channels; none on admin/login (DSN-05.8, DSN-05.15).
- Network log on first load shows no request to chat or social domains (DSN-05.6).
- Contrast numbers for every item recorded in the review (DSN-05.7); hit areas measured (DSN-05.3).
- Screenshots at 390 px and 1440 px in every theme, with consent banner shown and with the mobile menu open (DSN-05.10).
- Reduced-motion emulation shows no movement (DSN-05.12); keyboard Tab shows the focus ring on each item (DSN-05.13).

## Anti-Patterns & Traps

- Embedding a vendor "WhatsApp chat widget" script: it loads tracking before consent and breaks a strict CSP.
- White glyph on `#25D366`: about 2:1, fails non-text contrast.
- Labels shown only on hover: invisible to touch and keyboard users; use the accessible name instead.
- Pulsing or bouncing "attention" animation on loop: distracting and fails motion guidance.
- Hard-coding social URLs in templates: they drift between pages and cannot be fixed without a deploy.
- A hub that sits on top of the cookie banner's buttons or the mobile menu panel.
- Hiding the hub by testing overlap with each section on every scroll event: it blinks in the gaps between them.
- Personal data (name, email, order contents) in the prefilled chat text or query string.

## Remediation Prompt

`prompts/remediation/48-social-hub.md`
