---
name: mobile-nav-menu
description: Standard mobile navigation (hamburger) menu for every public site - three-line icon that morphs into an X, floating card panel under the header with staggered links and a dimmed backdrop, focus trap and focus return, scroll lock that preserves position, Escape and backdrop close, auto-close on desktop width, grouped links, inert/aria-hidden when closed, 44px targets, prefers-reduced-motion, works without JavaScript and without a framework. Read before building, replacing, or reviewing any mobile menu, nav drawer, or hamburger button.
metadata:
  kind: guardrail
  pack: design
---

# Mobile Navigation Menu

## Purpose & Scope

One mobile menu for every project, so it looks and behaves the same everywhere and never ships the usual defects: icons that do not change state, panels that keep focus behind them, pages that scroll under an open menu, menus that stay open after resizing to desktop, and anchor links that land in the wrong place. The visual model is a three-line icon that becomes an X and a card panel that drops under the header; the behaviour model adds a focus trap, a position-preserving scroll lock, grouped links and a desktop auto-close.

It is framework-agnostic: a small vanilla module drives server-rendered HTML (Askama, Blade, Jinja, plain HTML); React or Next.js keep the same markup, classes and behaviour.

## Applies When

A site or app has a header navigation that collapses below a breakpoint (default `1024px`) into a toggle button.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSN-04.1 | The toggle is a `<button type="button">` with `aria-controls` pointing to the panel, `aria-expanded` reflecting state, and an `aria-label` that switches between "open menu" and "close menu" in the site language | H |
| DSN-04.2 | The icon is three lines that morph into an X on open (outer lines translate and rotate 45deg, middle line fades and scales down) using `transform` and `opacity` only, `transform-box: fill-box` and a centered origin | M |
| DSN-04.3 | The panel is a card anchored under the header (rounded, elevated, inset from the screen edges, `max-height` within the viewport with its own `overflow-y: auto` and `overscroll-behavior: contain`), not a full-screen takeover | M |
| DSN-04.4 | Opening fades and slides the panel in from `translateY(-10px) scale(0.98)` with an ease-out of about 250 ms; closing is shorter (0.6x to 0.7x); links stagger in by 30 ms each, capped at the first 8 | M |
| DSN-04.5 | A dimmed backdrop covers the page behind the panel; clicking it closes the menu and returns focus to the toggle | M |
| DSN-04.6 | While open, Tab and Shift+Tab cycle only through the toggle and the panel's focusable elements; on open, focus moves to the first link without scrolling | H |
| DSN-04.7 | Escape closes the menu and returns focus to the toggle | H |
| DSN-04.8 | While open, the page does not scroll behind the panel, and on close the scroll position is restored exactly (no jump to top) | H |
| DSN-04.9 | When closed, the panel is `inert` and `aria-hidden="true"`, so no link inside it is focusable or announced | H |
| DSN-04.10 | Activating a link closes the menu before navigation, so same-page anchors land on their target (with `scroll-margin-top` for the sticky header) and other pages open normally | M |
| DSN-04.11 | Crossing the desktop breakpoint while open closes the menu and releases the scroll lock without moving focus | M |
| DSN-04.12 | Long menus group links under short visible titles; the current page link has `aria-current="page"` | L |
| DSN-04.13 | Toggle and every link have at least a 44x44 px hit area | H |
| DSN-04.14 | `prefers-reduced-motion: reduce` removes the slide, scale and stagger (instant state change or a short fade) | H |
| DSN-04.15 | Without JavaScript every link stays reachable: the toggle stays `hidden` and the panel renders as a static list; the script reveals the toggle and enables the collapsed mode | H |
| DSN-04.16 | No framework or third-party library is required; the module has no inline `<script>` or `style=""` attributes so it runs under a strict CSP (`script-src 'self'`, `style-src 'self'`) | M |
| DSN-04.17 | On mobile, site settings (theme, language) live inside the menu as a labeled group, not as extra icons in the header. The theme group is a row of buttons (light, dark, system) with `aria-pressed`, drives the same state as the desktop control, and is hidden without JavaScript | M |

## Detection

1. Find the toggle: `rg -n "aria-controls|hamburger|burger|mobile-?menu|nav-toggle" --glob '!node_modules'`. Check `type="button"`, `aria-expanded`, `aria-controls` and an `aria-label` that changes with state (DSN-04.1).
2. Open the page at 390 px wide. Open the menu with the keyboard only: focus must land on the first link; Tab past the last link must return to the toggle; Escape must close and focus the toggle (DSN-04.6, DSN-04.7).
3. Scroll halfway down, open, try to scroll, close: the page must not move behind the panel and must stay at the same position afterwards (DSN-04.8).
4. With the menu closed, Tab through the page: no hidden menu link may receive focus; an accessibility tree dump must not list them (DSN-04.9).
5. Open the menu, resize to 1280 px: the menu must close and the page must scroll again (DSN-04.11).
6. Click a same-page anchor in the menu: the target heading must be visible below the sticky header (DSN-04.10).
7. Emulate `prefers-reduced-motion: reduce` and disable JavaScript; repeat (DSN-04.14, DSN-04.15).
8. `rg -n "transition: all|style=\"|<script>" <menu files>` must find nothing (DSN-04.16).
9. At 390 px the header shows only the brand, the main action and the toggle; change the theme from the menu and check that the desktop control agrees (DSN-04.17).

## Fix Recipes

### Markup (server-rendered HTML; same in Askama, Blade, Jinja or JSX)

```html
<header class="site-header" data-nav-root data-nav-breakpoint="1024">
  <a class="brand" href="/">…</a>
  <nav class="nav-desktop" aria-label="Principal">…</nav>
  <button type="button" class="nav-burger" data-nav-toggle hidden
          aria-expanded="false" aria-controls="nav-panel"
          aria-label="Abrir menú" data-label-open="Abrir menú" data-label-close="Cerrar menú">
    <svg class="nav-burger__icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <rect class="nav-burger__line nav-burger__line--1" x="3" y="6" width="18" height="2" rx="1"/>
      <rect class="nav-burger__line nav-burger__line--2" x="3" y="11" width="18" height="2" rx="1"/>
      <rect class="nav-burger__line nav-burger__line--3" x="3" y="16" width="18" height="2" rx="1"/>
    </svg>
  </button>
  <div class="nav-backdrop" data-nav-backdrop aria-hidden="true"></div>
  <nav id="nav-panel" class="nav-panel" data-nav-panel aria-label="Menú">
    <div class="nav-panel__group">
      <p class="nav-panel__title">Servicios</p>
      <a class="nav-panel__link" href="/#servicios">Servicios</a>
    </div>
  </nav>
</header>
```

### Styles (tokens are examples; map them to the project's design tokens)

```css
.nav-burger { display: none; place-items: center; width: 44px; height: 44px; border: 0; background: none; color: inherit; }
.nav-burger__icon { width: 24px; height: 24px; fill: currentColor; }
.nav-burger__line { transform-box: fill-box; transform-origin: center;
  transition: transform .35s cubic-bezier(.22,1,.36,1), opacity .2s ease; }
.nav-burger[aria-expanded="true"] .nav-burger__line--1 { transform: translateY(5px) rotate(45deg); }
.nav-burger[aria-expanded="true"] .nav-burger__line--2 { opacity: 0; transform: scaleX(.2); }
.nav-burger[aria-expanded="true"] .nav-burger__line--3 { transform: translateY(-5px) rotate(-45deg); }

/* Without JS (no .nav-js on <html>) the panel is a static list under the header. */
.nav-panel__link { display: flex; align-items: center; min-height: 44px; }
.nav-backdrop { display: none; }

@media (max-width: 1023.98px) {
  .nav-js .nav-desktop { display: none; }
  .nav-js .nav-burger { display: inline-grid; }
  .nav-js [data-nav-root] { position: sticky; top: 0; isolation: isolate; }
  .nav-js .nav-panel {
    position: absolute; top: 100%; left: .75rem; right: .75rem; z-index: 20;
    margin-top: .5rem; max-height: calc(100svh - 6.5rem); overflow-y: auto; overscroll-behavior: contain;
    border-radius: 1.25rem; background: var(--color-elevado); border: 1px solid var(--color-line);
    box-shadow: 0 24px 56px -24px rgb(0 0 0 / .35);
    opacity: 0; visibility: hidden; pointer-events: none;
    transform: translateY(-10px) scale(.98); transform-origin: top center;
    transition: opacity .17s ease-in, transform .2s ease-in, visibility 0s linear .2s;
  }
  .nav-js .nav-panel.is-open {
    opacity: 1; visibility: visible; pointer-events: auto; transform: none;
    transition: opacity .25s ease-out, transform .25s cubic-bezier(.22,1,.36,1), visibility 0s;
  }
  .nav-js .nav-panel__link { opacity: 0; transform: translateY(-6px);
    transition: opacity .25s ease-out, transform .3s ease-out; }
  .nav-js .nav-panel.is-open .nav-panel__link { opacity: 1; transform: none; }
  .nav-js .nav-panel.is-open .nav-panel__link:nth-of-type(2) { transition-delay: 30ms; }
  /* … continue 30 ms per item up to the 8th; later items share the 8th delay. */
  .nav-js .nav-backdrop { display: block; position: fixed; inset: 0; z-index: 10;
    background: rgb(0 0 0 / .45); opacity: 0; pointer-events: none; transition: opacity .2s ease; }
  .nav-js .nav-backdrop.is-open { opacity: 1; pointer-events: auto; }
}
html.nav-open body { position: fixed; inset-inline: 0; overflow: hidden; }

@media (prefers-reduced-motion: reduce) {
  .nav-burger__line, .nav-panel, .nav-panel__link, .nav-backdrop { transition: none !important; }
  .nav-js .nav-panel, .nav-js .nav-panel__link { transform: none; }
}
```

### Behaviour (vanilla module, `assets/js/menu.js`, loaded with `defer`)

```js
(() => {
  const root = document.querySelector('[data-nav-root]');
  if (!root) return;
  const html = document.documentElement;
  const toggle = root.querySelector('[data-nav-toggle]');
  const panel = document.getElementById(toggle.getAttribute('aria-controls'));
  const backdrop = root.querySelector('[data-nav-backdrop]');
  const desktop = window.matchMedia(`(min-width: ${root.dataset.navBreakpoint || 1024}px)`);
  const focusables = () => [toggle, ...panel.querySelectorAll('a[href], button:not([disabled])')];
  let savedY = 0;

  function setClosedState() {
    panel.inert = true; panel.setAttribute('aria-hidden', 'true');
  }
  function open() {
    savedY = window.scrollY;
    document.body.style.top = `-${savedY}px`;          // CSSOM: allowed under style-src 'self'
    html.classList.add('nav-open');
    panel.inert = false; panel.removeAttribute('aria-hidden');
    panel.classList.add('is-open'); backdrop.classList.add('is-open');
    toggle.setAttribute('aria-expanded', 'true');
    toggle.setAttribute('aria-label', toggle.dataset.labelClose);
    requestAnimationFrame(() => focusables()[1]?.focus({ preventScroll: true }));
  }
  function close({ returnFocus }) {
    if (toggle.getAttribute('aria-expanded') !== 'true') return;
    html.classList.remove('nav-open');
    document.body.style.top = '';
    window.scrollTo({ top: savedY, behavior: 'instant' });
    panel.classList.remove('is-open'); backdrop.classList.remove('is-open');
    setClosedState();
    toggle.setAttribute('aria-expanded', 'false');
    toggle.setAttribute('aria-label', toggle.dataset.labelOpen);
    if (returnFocus) toggle.focus({ preventScroll: true });
  }

  toggle.addEventListener('click', () =>
    toggle.getAttribute('aria-expanded') === 'true' ? close({ returnFocus: true }) : open());
  backdrop.addEventListener('click', () => close({ returnFocus: true }));
  // Runs before the browser follows the link: the lock is released first, so anchors land correctly.
  panel.addEventListener('click', (e) => { if (e.target.closest('a[href]')) close({ returnFocus: false }); });
  document.addEventListener('keydown', (e) => {
    if (toggle.getAttribute('aria-expanded') !== 'true') return;
    if (e.key === 'Escape') { close({ returnFocus: true }); return; }
    if (e.key !== 'Tab') return;
    const nodes = focusables();
    const i = nodes.indexOf(document.activeElement);
    const next = e.shiftKey ? (i <= 0 ? nodes.length - 1 : i - 1) : (i === nodes.length - 1 ? 0 : i + 1);
    e.preventDefault(); nodes[next].focus();
  });
  desktop.addEventListener('change', (e) => { if (e.matches) close({ returnFocus: false }); });

  html.classList.add('nav-js');
  setClosedState();
  toggle.hidden = false;
})();
```

### React / Next.js

Keep the same markup and classes. Hold `open` in state; run `open()`/`close()` side effects in an effect keyed on `open` (save `scrollY`, toggle `html.nav-open`, restore with `window.scrollTo`); render the panel through a portal only if the header creates a stacking context that clips it; keep `inert={!open}` and `aria-hidden={!open}` on the panel.

## Verification

- Keyboard-only run at 390 px: open with Enter, focus on first link, Tab cycles inside, Escape closes and focuses the toggle (DSN-04.6, DSN-04.7).
- Screen reader or accessibility-tree dump: toggle announced as "Abrir menú, botón, contraído" then "Cerrar menú, expandido"; closed panel links absent (DSN-04.1, DSN-04.9).
- Scroll position recorded before open equals `window.scrollY` after close (DSN-04.8).
- Resize test, anchor test, reduced-motion emulation and JavaScript-disabled render as in Detection (DSN-04.10, DSN-04.11, DSN-04.14, DSN-04.15).
- Measured hit areas >= 44x44 px for the toggle and every link (DSN-04.13).
- Screenshots of closed and open states at 390 px in every shipped theme.

## Anti-Patterns & Traps

- Swapping the icon with `innerHTML` or two separate SVGs instead of morphing the lines; the state change is lost for motion and harder to test.
- `display: none` toggled on the panel: kills the exit animation. Use `visibility` with a delayed transition and `inert` for semantics.
- Setting only `overflow: hidden` on `body`: iOS Safari still scrolls and the position jumps on close. Use the fixed-body lock with a saved `scrollY`.
- Returning focus to the toggle after a link click: it steals the user away from the anchor they chose.
- Forgetting `aria-hidden`/`inert` on the closed panel: screen readers read the whole menu twice.
- Animating `height`, `top` or `max-height` to open the panel (layout thrash; DSN-02.20).
- A menu that only works with JavaScript: the toggle must start `hidden` and the links must render statically.
- Bouncy overshoot on the X icon or the panel (everyday UI, DSN-02.10).

## Remediation Prompt

`prompts/remediation/47-mobile-nav-menu.md`
