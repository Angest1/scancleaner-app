#!/usr/bin/env node
// Lightweight headless Playwright runtime verifier: checks 0 pageerror, 0 console.error,
// 0 local-origin HTTP >= 400, and captures compact accessibility (a11y) snapshot <= 3,000 chars per route.
// Gracefully degrades if Playwright is not installed in the target project.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

const MAX_A11Y_CHARS = 3000;

function parseArgs(argv) {
  const opts = {
    url: '',
    routes: ['/'],
    startCmd: '',
    cwd: process.cwd(),
    timeoutMs: 20_000,
    screenshotOnFail: false,
    json: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--url' && argv[i + 1]) opts.url = argv[++i];
    else if (a === '--routes' && argv[i + 1]) opts.routes = argv[++i].split(',').map((r) => r.trim()).filter(Boolean);
    else if (a === '--start-cmd' && argv[i + 1]) opts.startCmd = argv[++i];
    else if (a === '--cwd' && argv[i + 1]) opts.cwd = path.resolve(argv[++i]);
    else if (a === '--timeout-ms' && argv[i + 1]) opts.timeoutMs = Math.max(2000, Number(argv[++i]) || 20_000);
    else if (a === '--screenshot-on-fail') opts.screenshotOnFail = true;
    else if (a === '--json') opts.json = true;
  }
  return opts;
}

function killTree(pid) {
  if (!pid) return;
  if (process.platform === 'win32') {
    spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
  } else {
    try {
      process.kill(-pid, 'SIGKILL');
    } catch {
      try {
        process.kill(pid, 'SIGKILL');
      } catch {
        // Already exited.
      }
    }
  }
}

async function waitForUrl(url, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(2000) });
      if (res.status < 500) return true;
    } catch {
      // Retry until ready.
    }
    await new Promise((r) => setTimeout(r, 350));
  }
  return false;
}

function loadPlaywright(cwd) {
  try {
    const req = createRequire(path.join(cwd, 'package.json'));
    return req('playwright');
  } catch {
    try {
      const req = createRequire(import.meta.url);
      return req('playwright');
    } catch {
      return null;
    }
  }
}

function compactA11y(text) {
  const clean = String(text || '').trim();
  if (clean.length <= MAX_A11Y_CHARS) return clean;
  return `${clean.slice(0, MAX_A11Y_CHARS - 20)}\n[a11y truncated]`;
}

export async function runRuntimeVerify(opts) {
  if (!opts.url) {
    return { status: 'error', exitCode: 2, message: 'Missing required --url <http://...>' };
  }
  const pw = loadPlaywright(opts.cwd);
  if (!pw) {
    return {
      status: 'skipped',
      exitCode: 0,
      message: 'Playwright is not installed in this project; runtime-verify degraded cleanly (not run).',
      routes: [],
    };
  }

  let serverProc = null;
  try {
    if (opts.startCmd) {
      const parts = opts.startCmd.match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g)?.map((s) => s.replace(/^['"]|['"]$/g, '')) || [];
      if (parts.length > 0) {
        serverProc = spawn(parts[0], parts.slice(1), {
          cwd: opts.cwd,
          stdio: 'ignore',
          windowsHide: true,
          detached: process.platform !== 'win32',
          shell: process.platform === 'win32',
        });
      }
      const ready = await waitForUrl(opts.url, opts.timeoutMs);
      if (!ready) {
        return { status: 'fail', exitCode: 1, message: `Server did not become ready at ${opts.url} within ${opts.timeoutMs}ms`, routes: [] };
      }
    }

    const baseOrigin = new URL(opts.url).origin;
    const browser = await pw.chromium.launch({ headless: true });
    const results = [];
    let failed = false;

    try {
      const context = await browser.newContext();
      for (const route of opts.routes) {
        const targetUrl = new URL(route, opts.url).toString();
        const page = await context.newPage();
        const pageErrors = [];
        const consoleErrors = [];
        const httpErrors = [];

        page.on('pageerror', (err) => pageErrors.push(err.message));
        page.on('console', (msg) => {
          if (msg.type() === 'error') consoleErrors.push(msg.text());
        });
        page.on('response', (res) => {
          try {
            if (new URL(res.url()).origin === baseOrigin && res.status() >= 400) {
              httpErrors.push(`${res.status()} ${res.url()}`);
            }
          } catch {
            // Ignore non-standard URL.
          }
        });

        await page.goto(targetUrl, { waitUntil: 'networkidle', timeout: opts.timeoutMs });

        let a11y = '';
        try {
          if (typeof page.locator('body').ariaSnapshot === 'function') {
            a11y = compactA11y(await page.locator('body').ariaSnapshot());
          } else if (page.accessibility && typeof page.accessibility.snapshot === 'function') {
            a11y = compactA11y(JSON.stringify(await page.accessibility.snapshot()));
          }
        } catch {
          a11y = '[a11y unavailable]';
        }

        const routeFailed = pageErrors.length > 0 || consoleErrors.length > 0 || httpErrors.length > 0;
        let screenshotPath = null;
        if (routeFailed) {
          failed = true;
          if (opts.screenshotOnFail) {
            const shotDir = path.join(opts.cwd, '.pingelo-cache', 'screenshots');
            fs.mkdirSync(shotDir, { recursive: true });
            const slug = route.replace(/[^a-z0-9]+/gi, '_').replace(/^_|_$/g, '') || 'root';
            screenshotPath = path.join(shotDir, `fail-${slug}-${Date.now()}.png`);
            await page.screenshot({ path: screenshotPath, fullPage: true });
          }
        }
        results.push({ route, url: targetUrl, ok: !routeFailed, pageErrors, consoleErrors, httpErrors, a11y, screenshotPath });
        await page.close();
      }
    } finally {
      await browser.close();
    }

    return {
      status: failed ? 'fail' : 'pass',
      exitCode: failed ? 1 : 0,
      routes: results,
    };
  } finally {
    if (serverProc?.pid) killTree(serverProc.pid);
  }
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const report = await runRuntimeVerify(opts);
  if (opts.json) {
    process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
  } else {
    process.stdout.write(`runtime-verify: ${report.status.toUpperCase()}${report.message ? ` — ${report.message}` : ''}\n`);
    for (const r of report.routes || []) {
      process.stdout.write(`  ${r.ok ? 'PASS' : 'FAIL'} ${r.route} (pageErrors=${r.pageErrors.length}, consoleErrors=${r.consoleErrors.length}, httpErrors=${r.httpErrors.length})\n`);
    }
  }
  process.exit(report.exitCode);
}

if (process.argv[1]?.endsWith('runtime-verify.mjs')) {
  main();
}
