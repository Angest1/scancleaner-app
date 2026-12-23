import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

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
    heavyCommandPatterns: [],
  };
}

export function loadBudget(projectRoot) {
  const base = defaultBudget();
  const file = path.join(projectRoot, '.agents', 'machine-budget.json');
  if (!fs.existsSync(file)) return base;
  try {
    const user = JSON.parse(fs.readFileSync(file, 'utf8'));
    return { ...base, ...user };
  } catch {
    return base;
  }
}

export function isHeavyCommand(command, budget) {
  const patterns = [...DEFAULT_HEAVY_PATTERNS, ...(budget.heavyCommandPatterns || [])];
  return patterns.some((p) => new RegExp(p, 'i').test(command));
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
  if (!command || !isHeavyCommand(command, budget)) return { heavy: false, reasons };

  const isMutants = /\bcargo\s+mutants\b/i.test(command);
  const listOnly = isMutants && /(?:^|\s)--list(?:-files)?\b/.test(command);
  if (isMutants && !listOnly) {
    const scoped = /(?:^|\s)(?:--in-diff|--file|-f|--re|-F|--examine-re)(?:=|\s)/.test(command);
    if (!scoped) {
      reasons.push('cargo mutants sin acotar: en Rust usa mutate-switch.py --diff (TST-01.23), o --in-diff con el diff de la fase, o --file con los módulos críticos (TST-01.17)');
    }
    if (!/(?:^|\s)--timeout(?:=|\s)/.test(command)) {
      reasons.push('cargo mutants sin --timeout por mutante (OPS-06.6)');
    }
    const jobs = flagValue(command, ['-j', '--jobs']);
    if (jobs !== null && jobs > budget.maxJobs) {
      reasons.push(`cargo mutants con -j ${jobs}; el presupuesto permite ${budget.maxJobs} (OPS-06.3)`);
    }
  }
  if (listOnly) return { heavy: true, reasons };

  if (resources.freeDiskGB !== null && resources.freeDiskGB < budget.minFreeDiskGB) {
    reasons.push(`disco libre ${resources.freeDiskGB.toFixed(1)} GB, bajo el mínimo de ${budget.minFreeDiskGB} GB (OPS-06.1)`);
  }
  if (resources.freeRamGB !== null && resources.freeRamGB < budget.minFreeRamGB) {
    reasons.push(`RAM libre ${resources.freeRamGB.toFixed(1)} GB, bajo el mínimo de ${budget.minFreeRamGB} GB (OPS-06.1)`);
  }
  const lowRamForLto = resources.freeRamGB !== null && resources.freeRamGB < (budget.minFreeRamForLtoGB ?? 8);
  if (resources.releaseFullLto && lowRamForLto && /\bcargo\b[^|;&]*--release\b/.test(command) && !/CARGO_PROFILE_RELEASE_LTO=/.test(command)) {
    reasons.push('build release con LTO completo y poca RAM: rustc puede quedarse sin memoria; para medir usa CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 y anótalo (OPS-06.12)');
  }
  if (resources.tempOnSystemDrive && /\bcargo\s+(?:test|nextest)\b/.test(command) && !/\b(?:TMP|TEMP|TMPDIR)=/.test(command)) {
    reasons.push('las pruebas escribirán bases y perfiles temporales en el disco del sistema: apunta TMP/TEMP al disco de compilación (OPS-06.13)');
  }
  if (resources.heavyJobsRunning !== null && resources.heavyJobsRunning >= budget.maxHeavyJobs) {
    reasons.push(`ya corre ${resources.heavyJobsRunning} trabajo pesado (cargo-mutants); el presupuesto permite ${budget.maxHeavyJobs} a la vez (OPS-06.2)`);
  }
  return { heavy: true, reasons };
}

function countProcesses(imageName) {
  const isWin = process.platform === 'win32';
  const res = isWin
    ? spawnSync('tasklist', ['/FI', `IMAGENAME eq ${imageName}.exe`, '/NH'], { encoding: 'utf8', timeout: 2000 })
    : spawnSync('pgrep', ['-x', imageName], { encoding: 'utf8', timeout: 2000 });
  if (res.error || res.status === null) return null;
  const out = String(res.stdout || '');
  if (isWin) return out.split(/\r?\n/).filter((l) => l.toLowerCase().startsWith(imageName.toLowerCase())).length;
  return out.split(/\r?\n/).filter((l) => l.trim()).length;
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

export function measureResources(projectRoot) {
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
    heavyJobsRunning: countProcesses('cargo-mutants'),
    releaseFullLto: hasFullReleaseLto(projectRoot),
    tempOnSystemDrive: tempOnSystemDrive(projectRoot),
  };
}

export function formatAdvice(reasons, budget) {
  return [
    'AVISO [presupuesto de la máquina | machine-budget]: este comando es pesado y no cumple el presupuesto:',
    ...reasons.map((r) => `- ${r}`),
    `Límites: ${budget.maxHeavyJobs} trabajo pesado a la vez, -j ${budget.maxJobs}, RAM libre >= ${budget.minFreeRamGB} GB, disco libre >= ${budget.minFreeDiskGB} GB (.agents/machine-budget.json).`,
    'Libera recursos, espera a que termine el otro trabajo o acota el comando. Confirma solo si el dueño lo aceptó.',
  ].join('\n');
}
