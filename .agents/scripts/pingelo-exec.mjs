#!/usr/bin/env node
// Smart terminal execution wrapper: cleans ANSI/CR noise, redacts secrets, saves .raw.log (24h TTL),
// and returns minimal summary on EXIT 0 or tool-extracted error block on EXIT != 0.
// Usage: node scripts/pingelo-exec.mjs [--cwd <dir>] [--max-chars 6000] [--timeout-ms 300000] [--json] -- <cmd> [args...]
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { DEFAULT_MAX_CHARS, trimCommandOutput } from './lib/exec-trimmer.mjs';
import { appendMetric } from './lib/metrics.mjs';

function parseCli(argv) {
  const opts = {
    cwd: process.cwd(),
    maxChars: DEFAULT_MAX_CHARS,
    timeoutMs: 300_000,
    json: false,
    cmd: [],
  };
  let i = 0;
  for (; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--') {
      opts.cmd = argv.slice(i + 1);
      break;
    } else if (a === '--cwd' && argv[i + 1]) {
      opts.cwd = path.resolve(argv[++i]);
    } else if (a === '--max-chars' && argv[i + 1]) {
      opts.maxChars = Math.max(400, Number(argv[++i]) || DEFAULT_MAX_CHARS);
    } else if (a === '--timeout-ms' && argv[i + 1]) {
      opts.timeoutMs = Math.max(1000, Number(argv[++i]) || 300_000);
    } else if (a === '--json') {
      opts.json = true;
    } else if (!a.startsWith('-')) {
      opts.cmd = argv.slice(i);
      break;
    }
  }
  return opts;
}

/** Quotes one argument safely for Windows cmd.exe when launching a .cmd/.bat shim. */
function quoteCmdArg(arg) {
  const s = String(arg);
  if (/^[A-Za-z0-9_./:=+-]+$/.test(s)) return s;
  return `"${s.replace(/"/g, '""')}"`;
}

/** Resolves .cmd/.exe on Windows cleanly without splitting paths containing spaces or triggering DEP0190. */
function resolveExecutable(bin, args, cwd) {
  if (process.platform !== 'win32') return { file: bin, args, opts: {} };
  let found = null;
  if (/[\\/]/.test(bin) && fs.existsSync(bin)) {
    found = bin;
  } else {
    const dirs = [path.join(cwd, 'node_modules', '.bin'), ...(process.env.PATH || '').split(path.delimiter)].filter(Boolean);
    for (const dir of dirs) {
      for (const ext of ['.exe', '.cmd', '.bat', '']) {
        const full = path.join(dir, bin.endsWith(ext) ? bin : `${bin}${ext}`);
        if (fs.existsSync(full) && fs.statSync(full).isFile()) {
          found = full;
          break;
        }
      }
      if (found) break;
    }
  }
  const target = found || bin;
  if (!found || /\.(cmd|bat)$/i.test(target)) {
    const cmdLine = `"${[quoteCmdArg(target), ...args.map(quoteCmdArg)].join(' ')}"`;
    return {
      file: process.env.ComSpec || 'cmd.exe',
      args: ['/d', '/s', '/c', cmdLine],
      opts: { windowsVerbatimArguments: true },
    };
  }
  return { file: target, args, opts: {} };
}

export function runExec({ cwd, cmd, maxChars = DEFAULT_MAX_CHARS, timeoutMs = 300_000 }) {
  return new Promise((resolve) => {
    const [bin, ...args] = cmd;
    const start = Date.now();
    const resolved = resolveExecutable(bin, args, cwd);
    const displayCmd = cmd.map((c) => (/\s/.test(c) ? JSON.stringify(c) : c)).join(' ');

    const child = spawn(resolved.file, resolved.args, {
      cwd,
      env: { ...process.env, NO_COLOR: '1', FORCE_COLOR: '0' },
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
      ...resolved.opts,
    });

    let raw = '';
    const MAX_CAPTURE = 8 * 1024 * 1024;
    const append = (chunk) => {
      if (raw.length < MAX_CAPTURE) raw += chunk.toString('utf8');
    };
    child.stdout.on('data', append);
    child.stderr.on('data', append);

    let timedOut = false;
    const timer = setTimeout(() => {
      timedOut = true;
      try {
        child.kill('SIGKILL');
      } catch {
        // Already gone.
      }
    }, timeoutMs);

    const finish = (code) => {
      clearTimeout(timer);
      const durationMs = Date.now() - start;
      const exitCode = timedOut ? 124 : (code ?? 1);
      if (timedOut) raw += `\nERROR: command timed out after ${timeoutMs}ms\n`;
      const result = trimCommandOutput({
        rootDir: cwd,
        command: displayCmd,
        exitCode,
        durationMs,
        rawOutput: raw,
        maxChars,
      });
      appendMetric(cwd, {
        event: 'pingelo_exec',
        command: bin,
        exitCode,
        durationMs,
        rawOutputChars: result.rawChars,
        trimmedOutputChars: result.trimmedChars,
      });
      resolve(result);
    };

    child.on('error', (err) => {
      raw += `\nERROR: failed to spawn ${bin}: ${err.message}\n`;
      finish(127);
    });
    child.on('close', finish);
  });
}

async function main() {
  const opts = parseCli(process.argv.slice(2));
  if (!opts.cmd.length) {
    process.stderr.write('Usage: node scripts/pingelo-exec.mjs [--cwd <dir>] [--max-chars 6000] [--timeout-ms 300000] [--json] -- <command> [args...]\n');
    process.exit(2);
  }
  const result = await runExec(opts);
  if (opts.json) {
    process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
  } else {
    process.stdout.write(`${result.output}\n`);
  }
  process.exit(result.exitCode);
}

if (process.argv[1]?.endsWith('pingelo-exec.mjs')) {
  main();
}
