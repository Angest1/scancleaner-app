import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { t } from './lang.mjs';

// Machine budget (OPS-06): limits a heavy command must respect before it runs.
// The project may override every value in `.agents/machine-budget.json`.

const GB = 1024 ** 3;

export const DEFAULT_HEAVY_PATTERNS = [
  '\\bcargo\\s+mutants\\b',
  '\\bmutate-switch\\.py\\b[^|;&]*--worktree\\b',
  '\\bcargo\\s+(?:build|test|clippy|check|nextest)\\b[^|;&]*--(?:workspace|release)\\b',
  '\\bdocker\\s+(?:compose\\s+[^|;&]*\\b(?:build|up\\b[^|;&]*--build)\\b|build\\b|buildx\\s+build\\b)',
];

export function defaultBudget(cpuCount = os.cpus().length) {
  return {
    mode: 'ask',
    maxHeavyJobs: 1,
    maxJobs: Math.max(1, Math.min(4, Math.floor(cpuCount / 2))),
    minFreeRamGB: 4,
    minFreeDiskGB: 20,
    buildDirMaxGB: 20,
    minFreeRamForLtoGB: 8,
    heavyProcessNames: ['cargo-mutants', 'cargo', 'docker-buildx'],
    heavyCommandPatterns: [],
  };
}

function readJsonObject(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return null;
  try {
    const parsed = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export function loadBudget(projectRoot, env = process.env) {
  const base = defaultBudget();
  const machineFile = env.PINGELO_MACHINE_BUDGET_PATH || path.join(os.homedir(), '.agents-machine-budget.json');
  const machine = readJsonObject(machineFile);
  const project = projectRoot ? readJsonObject(path.join(projectRoot, '.agents', 'machine-budget.json')) : null;
  const merged = { ...base, ...(machine || {}), ...(project || {}) };
  const envMode = String(env.PINGELO_BUDGET_MODE || '').trim().toLowerCase();
  if (envMode === 'ask' || envMode === 'warn' || envMode === 'off') merged.mode = envMode;
  if (env.PINGELO_MIN_FREE_RAM_GB !== undefined && env.PINGELO_MIN_FREE_RAM_GB !== '') {
    const ram = Number(env.PINGELO_MIN_FREE_RAM_GB);
    if (Number.isFinite(ram) && ram >= 0) merged.minFreeRamGB = ram;
  }
  return merged;
}

/** Drops heredoc bodies and quoted string literals so prose/edit scripts mentioning heavy commands never false-positive. */
export function stripNonExecutableText(command) {
  return String(command || '')
    .replace(/<<-?\s*(['"]?)(\w+)\1[^\n]*\r?\n[\s\S]*?(?:\r?\n[ \t]*\2(?=[ \t]*(?:\r?\n|$))|$)/g, '')
    .replace(/'[^']*'/g, "''")
    .replace(/"(?:\\.|[^"\\])*"/g, '""');
}

export function isHeavyCommand(command, budget) {
  const execText = stripNonExecutableText(command);
  const patterns = [...DEFAULT_HEAVY_PATTERNS, ...(budget.heavyCommandPatterns || [])];
  return patterns.some((p) => new RegExp(p, 'i').test(execText));
}

function flagValue(command, names) {
  for (const n of names) {
    const m = command.match(new RegExp(`(?:^|\\s)${n}(?:=|\\s+)(\\d+)`));
    if (m) return Number(m[1]);
  }
  return null;
}

// Pure check: the caller supplies the measured resources, so tests stay deterministic.
export function evaluateCommand(command, budget, resources) {
  const reasons = [];
  const execCmd = stripNonExecutableText(command);
  if (!execCmd || !isHeavyCommand(execCmd, budget)) return { heavy: false, reasons };

  const isMutants = /\bcargo\s+mutants\b/i.test(execCmd);
  const listOnly = isMutants && /(?:^|\s)--list(?:-files)?\b/.test(execCmd);
  if (isMutants && !listOnly) {
    const scoped = /(?:^|\s)(?:--in-diff|--file|-f|--re|-F|--examine-re)(?:=|\s)/.test(execCmd);
    if (!scoped) {
      reasons.push(t('cargo mutants without a scope: in Rust use mutate-switch.py --diff (TST-01.23), or --in-diff with the diff of the phase, or --file with the critical modules (TST-01.17)', 'cargo mutants sin acotar: en Rust usa mutate-switch.py --diff (TST-01.23), o --in-diff con el diff de la fase, o --file con los módulos críticos (TST-01.17)'));
    }
    if (!/(?:^|\s)--timeout(?:=|\s)/.test(execCmd)) {
      reasons.push(t('cargo mutants without a --timeout per mutant (OPS-06.6)', 'cargo mutants sin --timeout por mutante (OPS-06.6)'));
    }
    const jobs = flagValue(execCmd, ['-j', '--jobs']);
    if (jobs !== null && jobs > budget.maxJobs) {
      reasons.push(t(`cargo mutants with -j ${jobs}; the budget allows ${budget.maxJobs} (OPS-06.3)`, `cargo mutants con -j ${jobs}; el presupuesto permite ${budget.maxJobs} (OPS-06.3)`));
    }
  }
  if (listOnly) return { heavy: true, reasons };

  if (resources.freeDiskGB !== null && resources.freeDiskGB < budget.minFreeDiskGB) {
    reasons.push(t(`free disk ${resources.freeDiskGB.toFixed(1)} GB, below the minimum of ${budget.minFreeDiskGB} GB (OPS-06.1)`, `disco libre ${resources.freeDiskGB.toFixed(1)} GB, bajo el mínimo de ${budget.minFreeDiskGB} GB (OPS-06.1)`));
  }
  if (resources.freeRamGB !== null && resources.freeRamGB < budget.minFreeRamGB) {
    reasons.push(t(`free RAM ${resources.freeRamGB.toFixed(1)} GB, below the minimum of ${budget.minFreeRamGB} GB (OPS-06.1)`, `RAM libre ${resources.freeRamGB.toFixed(1)} GB, bajo el mínimo de ${budget.minFreeRamGB} GB (OPS-06.1)`));
  }
  const lowRamForLto = resources.freeRamGB !== null && resources.freeRamGB < (budget.minFreeRamForLtoGB ?? 8);
  if (resources.releaseFullLto && lowRamForLto && /\bcargo\b[^|;&]*--release\b/.test(execCmd) && !/CARGO_PROFILE_RELEASE_LTO=/.test(execCmd)) {
    reasons.push(t('release build with full LTO and little RAM: rustc may run out of memory; to measure use CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 and note it (OPS-06.12)', 'build release con LTO completo y poca RAM: rustc puede quedarse sin memoria; para medir usa CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 y anótalo (OPS-06.12)'));
  }
  if (resources.tempOnSystemDrive && /\bcargo\s+(?:test|nextest)\b/.test(execCmd) && !/\b(?:TMP|TEMP|TMPDIR)=/.test(execCmd)) {
    reasons.push(t('the tests will write temporary databases and profiles to the system drive: point TMP/TEMP to the build drive (OPS-06.13)', 'las pruebas escribirán bases y perfiles temporales en el disco del sistema: apunta TMP/TEMP al disco de compilación (OPS-06.13)'));
  }
  if (resources.heavyJobsRunning !== null && resources.heavyJobsRunning >= budget.maxHeavyJobs) {
    reasons.push(t(`${resources.heavyJobsRunning} heavy job already running; the budget allows ${budget.maxHeavyJobs} at a time (OPS-06.2)`, `ya corre ${resources.heavyJobsRunning} trabajo pesado; el presupuesto permite ${budget.maxHeavyJobs} a la vez (OPS-06.2)`));
  }
  return { heavy: true, reasons };
}

function countProcesses(imageName) {
  const isWin = process.platform === 'win32';
  const res = isWin
    ? spawnSync('tasklist', ['/FI', `IMAGENAME eq ${imageName}.exe`, '/NH'], { encoding: 'utf8', timeout: 2000, windowsHide: true })
    : spawnSync('pgrep', ['-x', imageName], { encoding: 'utf8', timeout: 2000 });
  if (res.error || res.status === null) return null;
  const out = String(res.stdout || '');
  if (isWin) return out.split(/\r?\n/).filter((l) => l.toLowerCase().startsWith(`${imageName.toLowerCase()}.exe`)).length;
  return out.split(/\r?\n/).filter((l) => l.trim()).length;
}

export function countHeavyProcesses(names = ['cargo-mutants', 'cargo', 'docker-buildx']) {
  let total = 0;
  let measured = false;
  for (const name of names) {
    const n = countProcesses(name);
    if (n !== null) {
      total += n;
      measured = true;
    }
  }
  return measured ? total : null;
}

export function hasFullReleaseLto(projectRoot) {
  try {
    const toml = fs.readFileSync(path.join(projectRoot, 'Cargo.toml'), 'utf8');
    const m = toml.match(/\[profile\.release\]([^[]*)/);
    return Boolean(m && /\blto\s*=\s*(?:true|"fat")/.test(m[1]));
  } catch {
    return false;
  }
}

// Windows only: the temp folder is on the system drive while the project lives on another one.
export function tempOnSystemDrive(projectRoot) {
  if (process.platform !== 'win32') return false;
  const drive = (p) => path.parse(path.resolve(p)).root.toUpperCase();
  const sys = (process.env.SystemDrive || 'C:').toUpperCase() + '\\';
  return drive(os.tmpdir()) === sys && drive(projectRoot) !== sys;
}

export function measureResources(projectRoot, budget = defaultBudget()) {
  let freeDiskGB = null;
  try {
    const s = fs.statfsSync(projectRoot);
    freeDiskGB = (Number(s.bavail) * Number(s.bsize)) / GB;
  } catch {
    freeDiskGB = null;
  }
  return {
    freeDiskGB,
    freeRamGB: os.freemem() / GB,
    heavyJobsRunning: countHeavyProcesses(budget.heavyProcessNames),
    releaseFullLto: hasFullReleaseLto(projectRoot),
    tempOnSystemDrive: tempOnSystemDrive(projectRoot),
  };
}

export function formatAdvice(reasons, budget) {
  return [
    t('WARNING [machine budget | machine-budget]: this command is heavy and does not meet the budget:', 'AVISO [presupuesto de la máquina | machine-budget]: este comando es pesado y no cumple el presupuesto:'),
    ...reasons.map((r) => `- ${r}`),
    t(`Limits: ${budget.maxHeavyJobs} heavy job at a time, -j ${budget.maxJobs}, free RAM >= ${budget.minFreeRamGB} GB, free disk >= ${budget.minFreeDiskGB} GB (.agents/machine-budget.json).`, `Límites: ${budget.maxHeavyJobs} trabajo pesado a la vez, -j ${budget.maxJobs}, RAM libre >= ${budget.minFreeRamGB} GB, disco libre >= ${budget.minFreeDiskGB} GB (.agents/machine-budget.json).`),
    t('Free resources, wait for the other job to finish or narrow the command. Confirm only if the owner accepted it.', 'Libera recursos, espera a que termine el otro trabajo o acota el comando. Confirma solo si el dueño lo aceptó.'),
  ].join('\n');
}
