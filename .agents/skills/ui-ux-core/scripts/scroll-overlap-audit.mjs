#!/usr/bin/env node
// Passive scroll-overlap audit (DSN-01.11). Scrolls a page in half-viewport steps, saves a screenshot
// per step and reports text that collides with other text or leaves the viewport sideways.
// Usage: node scroll-overlap-audit.mjs --url http://127.0.0.1:8080/ --out shots/390-dark \
//          --width 390 --height 844 [--theme dark|light] [--port 9334] [--chrome <path>] [--wait 6000]
//          [--cookie name=value]   (or AUDIT_COOKIE=name=value: a local test session for pages behind a login)
// Run it at 360, 390, 414 and 1440 px in every theme before closing a visual phase.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { openBrowser, parseArgs, sleep } from './cdp.mjs';

const a = parseArgs(process.argv.slice(2), { width: 390, height: 844, port: 9334, wait: 6000, out: 'overlap-audit' });
if (!a.url) { console.error('Missing --url'); process.exit(2); }
mkdirSync(a.out, { recursive: true });

// Runs in the page. Pairs in different fixed or sticky layers are skipped (a fixed bar over
// scrolling text is not a layout bug), the site header is compared only with itself, and inline elements are measured by their line boxes, so
// bold text that wraps is not reported as a collision.
const DETECT = `(() => {
  const opacity = (el) => { let o = 1; for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
    const cs = getComputedStyle(n); if (cs.display === 'none' || cs.visibility === 'hidden') return 0; o *= parseFloat(cs.opacity || '1'); } return o; };
  const layer = (el) => { for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
    const p = getComputedStyle(n).position; if (p === 'fixed' || p === 'sticky') return n; } return null; };
  const boxes = (el) => getComputedStyle(el).display === 'inline' ? [...el.getClientRects()] : [el.getBoundingClientRect()];
  const label = (el) => (el.textContent || el.getAttribute('aria-label') || '').trim().replace(/\\s+/g, ' ').slice(0, 45);
  const H = innerHeight, W = innerWidth;
  const header = document.querySelector('body > header, header');
  const items = [...document.querySelectorAll('h1,h2,h3,h4,h5,p,a,button,li,figcaption,label,dt,dd,small,strong,em,span')].filter((el) => {
    const hasText = [...el.childNodes].some((c) => c.nodeType === 3 && c.textContent.trim().length > 1) || el.matches('a,button');
    if (!hasText) return false;
    const r = el.getBoundingClientRect();
    if (r.width < 4 || r.height < 4 || r.bottom < 0 || r.top > H || r.right < 0 || r.left > W) return false;
    return opacity(el) > 0.25; });
  const overflow = [...new Set(items.filter((el) => { const r = el.getBoundingClientRect(); return r.left < -2 || r.right > W + 2; }).map(label))];
  const overlaps = [];
  for (let i = 0; i < items.length; i++) for (let j = i + 1; j < items.length; j++) {
    const x = items[i], y = items[j];
    if (x.contains(y) || y.contains(x) || layer(x) !== layer(y)) continue;
    if (header && header.contains(x) !== header.contains(y)) continue;
    let worst = 0;
    for (const p of boxes(x)) for (const q of boxes(y)) {
      const w = Math.min(p.right, q.right) - Math.max(p.left, q.left), h = Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top);
      if (w > 2 && h > 2) worst = Math.max(worst, (w * h) / Math.min(p.width * p.height, q.width * q.height));
    }
    if (worst >= 0.15) overlaps.push([label(x), label(y), Math.round(worst * 100)]);
  }
  return { overlaps: overlaps.slice(0, 12), overflow: overflow.slice(0, 6) };
})()`;

const b = await openBrowser({ chrome: a.chrome, port: a.port, width: a.width, height: a.height, theme: a.theme });
try {
  const cookie = a.cookie || process.env.AUDIT_COOKIE;
  if (cookie) {
    const eq = cookie.indexOf('=');
    if (eq < 1) throw new Error('--cookie must be name=value');
    await b.cmd('Network.setCookie', { name: cookie.slice(0, eq), value: cookie.slice(eq + 1), url: a.url, httpOnly: true });
  }
  await b.cmd('Page.navigate', { url: a.url });
  await sleep(Number(a.wait));
  const total = await b.evaluate('document.documentElement.scrollHeight');
  const problems = [];
  let step = 0;
  for (let y = 0; y < total; y += Math.round(Number(a.height) * 0.5), step++) {
    await b.evaluate(`window.scrollTo(0, ${y})`);
    await sleep(700);
    const found = await b.evaluate(DETECT);
    const shot = await b.cmd('Page.captureScreenshot', { format: 'jpeg', quality: 60 });
    const name = `${String(step).padStart(3, '0')}-y${y}.jpg`;
    writeFileSync(join(a.out, name), Buffer.from(shot.result.data, 'base64'));
    if (found.overlaps.length || found.overflow.length) problems.push({ y, shot: name, ...found });
  }
  writeFileSync(join(a.out, 'overlaps.json'), JSON.stringify({ url: a.url, width: a.width, height: a.height, theme: a.theme || 'default', total, problems }, null, 1));
  console.log(`steps ${step}, steps with problems ${problems.length} -> ${join(a.out, 'overlaps.json')}`);
  process.exitCode = problems.length ? 1 : 0;
} finally {
  b.close();
}
