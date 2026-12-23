// Minimal Chrome DevTools Protocol client shared by the passive audit scripts (no dependencies).
// Passive only: the scripts load pages, scroll and read layout; they never submit forms.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export function parseArgs(argv, defaults) {
  const out = { ...defaults };
  for (let i = 0; i < argv.length; i++) {
    const m = argv[i].match(/^--([a-z-]+)(?:=(.*))?$/);
    if (!m) continue;
    out[m[1]] = m[2] !== undefined ? m[2] : argv[++i];
  }
  return out;
}

function findChrome(explicit) {
  const candidates = [
    explicit,
    process.env.CHROME_PATH,
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
  ].filter(Boolean);
  const found = candidates.find((c) => existsSync(c));
  if (!found) throw new Error('Chrome not found: pass --chrome or set CHROME_PATH');
  return found;
}

export async function openBrowser({ chrome, port = 9334, width, height, theme }) {
  const profile = mkdtempSync(join(tmpdir(), 'cdp-audit-'));
  const proc = spawn(findChrome(chrome), [
    '--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--hide-scrollbars', 'about:blank',
  ]);
  let wsUrl;
  for (let i = 0; i < 60 && !wsUrl; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      wsUrl = list.find((t) => t.type === 'page')?.webSocketDebuggerUrl;
    } catch { /* not ready yet */ }
    if (!wsUrl) await sleep(250);
  }
  if (!wsUrl) { proc.once('exit', () => rmSync(profile, { recursive: true, force: true })); proc.kill(); throw new Error('Chrome did not open a debugging target in 15 s'); }
  const sock = new WebSocket(wsUrl);
  const pending = new Map();
  const listeners = [];
  let id = 0;
  sock.onmessage = (e) => {
    const msg = JSON.parse(e.data);
    if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
    if (msg.method) for (const fn of listeners) fn(msg);
  };
  await new Promise((r) => { sock.onopen = r; });
  const cmd = (method, params = {}) => new Promise((resolve, reject) => {
    const n = ++id;
    const timer = setTimeout(() => { pending.delete(n); reject(new Error(`CDP timeout: ${method}`)); }, 30000);
    pending.set(n, (m) => { clearTimeout(timer); resolve(m); });
    sock.send(JSON.stringify({ id: n, method, params }));
  });
  const evaluate = async (expression) =>
    (await cmd('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
  const mobile = Number(width) < 768;
  await cmd('Emulation.setDeviceMetricsOverride', { width: Number(width), height: Number(height), deviceScaleFactor: 1, mobile });
  if (theme) await cmd('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }] });
  await cmd('Page.enable');
  await cmd('Runtime.enable');
  // The temporary profile is removed once Chrome exits (OPS-06.13): leftover profiles fill the system drive.
  const removeProfile = () => { try { rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { /* still locked */ } };
  proc.once('exit', removeProfile);
  const close = () => { try { sock.close(); } catch { /* closed */ } proc.kill(); };
  return { cmd, evaluate, on: (fn) => listeners.push(fn), close };
}
