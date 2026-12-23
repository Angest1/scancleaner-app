#!/usr/bin/env node
// Passive consent banner check (LEG-03.10). Loads the site in headless Chrome with
// the analytics hosts blocked, then: (1) checks the banner layout, (2) rejects and confirms that no
// third-party host is contacted, (3) reopens the banner, accepts and confirms that consent starts as
// denied and that the tracked URL carries no personal data. It clicks only the banner's own buttons.
// Usage: node consent-check.mjs --base http://127.0.0.1:8080 [--width 390 --height 844 --port 9335]
//   [--banner '#consent'] [--reject '[data-choice=reject]'] [--accept '[data-choice=accept]']
//   [--reopen '[data-cookie-preferences]'] [--floating '.social-hub a'] [--page /contact]
//   Git Bash rewrites a leading "/" in arguments into a Windows path: prefix with MSYS_NO_PATHCONV=1.
//   [--block 'google-analytics.com,googletagmanager.com,analytics.google.com']
import { openBrowser, parseArgs, sleep } from './cdp.mjs';

const a = parseArgs(process.argv.slice(2), {
  width: 390, height: 844, port: 9335, banner: '#consent', reject: '[data-choice=reject]', accept: '[data-choice=accept]',
  reopen: '[data-cookie-preferences]', floating: '.social-hub a', page: '/',
  block: 'google-analytics.com,googletagmanager.com,analytics.google.com,connect.facebook.net',
});
if (!a.base) { console.error('Missing --base'); process.exit(2); }
const SECRETS = { email: 'ana@ejemplo.cl', token: 'tok-9f8e7d', gclid: 'gclid-test-123' };
const own = new URL(a.base).host;
const checks = [];
const check = (name, ok, detail) => checks.push({ name, ok: Boolean(ok), detail });
const q = JSON.stringify;

const b = await openBrowser({ chrome: a.chrome, port: a.port, width: a.width, height: a.height });
const requests = [];
b.on((m) => { if (m.method === 'Network.requestWillBeSent') requests.push(m.params.request.url); });
try {
  await b.cmd('Network.enable');
  await b.cmd('Network.setBlockedURLs', { urls: a.block.split(',').map((h) => `*${h.trim()}*`) });
  const go = async (path, wait = 5000) => { await b.cmd('Page.navigate', { url: new URL(path, a.base).href }); await sleep(wait); };

  await go('/');
  const layout = await b.evaluate(`(() => {
    const ban = document.querySelector(${q(a.banner)}); if (!ban || ban.hidden || !ban.offsetParent) return null;
    const rb = ban.getBoundingClientRect();
    const hit = [...document.querySelectorAll(${q(a.floating)})].filter((e) => e.offsetParent && !ban.contains(e)).filter((e) => {
      const r = e.getBoundingClientRect(); return Math.min(r.right, rb.right) - Math.max(r.left, rb.left) > 1 && Math.min(r.bottom, rb.bottom) - Math.max(r.top, rb.top) > 1; });
    const btn = [${q(a.reject)}, ${q(a.accept)}].map((s) => ban.querySelector(s)).map((x) => x && [Math.round(x.getBoundingClientRect().width), Math.round(x.getBoundingClientRect().height), getComputedStyle(x).backgroundColor, getComputedStyle(x).color]);
    return { collisions: hit.length, buttons: btn, offscreen: rb.bottom > innerHeight + 1 || rb.right > innerWidth + 1 };
  })()`);
  check('banner shown on first visit', layout, layout);
  if (layout) {
    check('banner does not collide with floating controls', layout.collisions === 0, layout.collisions);
    check('banner fits the viewport', !layout.offscreen, layout.offscreen);
    const [r, ac] = layout.buttons;
    check('reject and accept are equally prominent', r && ac && r.join('|') === ac.join('|'), layout.buttons);
  }

  await b.evaluate(`document.querySelector(${q(a.banner + ' ' + a.reject)})?.click()`);
  await sleep(3000);
  requests.length = 0;
  await go(a.page, 4000);
  await go('/', 4000);
  const foreign = [...new Set(requests.map((u) => { try { return new URL(u).host; } catch { return ''; } }))].filter((h) => h && h !== own);
  check('after reject, no third-party host is contacted', foreign.length === 0, foreign);
  check('after reject, the banner stays closed', await b.evaluate(`(() => { const x = document.querySelector(${q(a.banner)}); return !x || x.hidden || !x.offsetParent; })()`));

  await b.evaluate(`document.querySelector(${q(a.reopen)})?.click()`);
  await sleep(1000);
  await b.evaluate(`document.querySelector(${q(a.banner + ' ' + a.accept)})?.click()`);
  await sleep(3000);
  requests.length = 0;
  const url = new URL(a.page, a.base);
  url.searchParams.set('utm_source', 'audit');
  for (const [k, v] of Object.entries(SECRETS)) url.searchParams.set(k, v);
  await go(url.href);
  const layer = (await b.evaluate('JSON.stringify((window.dataLayer || []).map((x) => Array.from(x)))')) || '[]';
  const firstConsent = JSON.parse(layer).find((e) => e[0] === 'consent');
  check('consent starts as denied (default before update)', firstConsent && firstConsent[1] === 'default' && /denied/.test(q(firstConsent[2])), firstConsent);
  const thirdParty = requests.filter((u) => { try { const x = new URL(u); return /^https?:$/.test(x.protocol) && x.host !== own; } catch { return false; } });
  const seen = decodeURIComponent(thirdParty.join(' ') + layer);
  const leaked = Object.values(SECRETS).filter((v) => seen.includes(v));
  check('third-party requests and dataLayer carry no email, token or click id', leaked.length === 0, leaked);
} finally {
  b.close();
}
for (const c of checks) console.log(`${c.ok ? 'PASS' : 'FAIL'} ${c.name}${c.ok ? '' : ` -> ${JSON.stringify(c.detail)}`}`);
process.exitCode = checks.every((c) => c.ok) ? 0 : 1;
