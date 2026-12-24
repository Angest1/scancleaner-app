// Deterministic zero-dependency repository profile detector (`lite` | `standard` | `factory`).
// Shared contract with pingelo-mcp via `.pingelo-cache/repo-profile.json`.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const PROFILE_CACHE_REL = '.pingelo-cache/repo-profile.json';
export const PROFILE_TTL_MS = 300_000;
export const LITE_MAX_FILES = 30;

const VALID_PROFILES = new Set(['lite', 'standard', 'factory']);
const VALID_CONFIGURED = new Set(['auto', 'lite', 'standard', 'factory']);
const SKIPPED_DIRS = new Set([
  'node_modules', '.git', 'dist', 'build', '.next', 'target', '__pycache__', '.venv',
  '.pingelo-cache', '.pingelo-worktrees', '.agents',
  'examples', 'example', 'fixtures', '__fixtures__', 'testdata', 'third_party', 'vendor',
]);
const SOURCE_EXTS = new Set([
  '.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs',
  '.py', '.pyi', '.rs', '.go', '.java', '.kt', '.c', '.h', '.cc', '.cpp', '.hpp',
  '.cs', '.php', '.rb', '.swift', '.vue', '.svelte', '.astro', '.lua', '.gd', '.wgsl', '.glsl',
]);
const MANIFEST_FILES = [
  '.agents/skills-lock.json', 'skills-lock.json', 'plan.json', '.pingelo/plan.json',
  'package.json', 'pyproject.toml', 'Cargo.toml', 'project.godot',
  'remotion.config.ts', 'remotion.config.mjs', 'remotion.config.js', 'video.spec.json',
];
const COMPLEX_DIRS = ['prisma', 'migrations', 'services', 'workers', 'src/game', 'supabase/migrations'];
const COMPLEX_FILES = ['project.godot', 'video.spec.json', 'remotion.config.ts', 'remotion.config.mjs', 'remotion.config.js'];

function readJsonSafe(file) {
  try {
    const parsed = JSON.parse(fs.readFileSync(file, 'utf8'));
    return parsed && typeof parsed === 'object' ? parsed : null;
  } catch {
    return null;
  }
}

export function readConfiguredProfile(rootDir) {
  for (const rel of ['.agents/skills-lock.json', 'skills-lock.json']) {
    const data = readJsonSafe(path.join(rootDir, rel));
    if (data && typeof data.profile === 'string' && VALID_CONFIGURED.has(data.profile)) {
      return data.profile;
    }
  }
  return 'auto';
}

export function findActivePlan(rootDir) {
  for (const rel of ['plan.json', '.pingelo/plan.json']) {
    const abs = path.join(rootDir, rel);
    const plan = readJsonSafe(abs);
    if (!plan || !Array.isArray(plan.phases)) continue;
    const hasPending = plan.phases.some((p) => p && (p.status === 'pending' || p.status === 'in_progress'));
    if (hasPending) return { active: true, rel, abs, plan };
  }
  return { active: false, rel: null, abs: null, plan: null };
}

export function computeManifestFingerprint(rootDir) {
  const hash = crypto.createHash('sha256');
  for (const rel of MANIFEST_FILES) {
    try {
      const st = fs.statSync(path.join(rootDir, rel));
      if (st.isFile()) hash.update(`${rel}:${Math.trunc(st.mtimeMs)}:${st.size}\n`);
    } catch {
      // Manifest absent.
    }
  }
  return hash.digest('hex').slice(0, 16);
}

function scanSources(rootDir) {
  let count = 0;
  let complexPath = false;
  const domainSet = new Set();
  const queue = [{ abs: rootDir, rel: '' }];
  let visited = 0;

  while (queue.length > 0 && visited < 4000) {
    const cur = queue.shift();
    visited += 1;
    let entries;
    try {
      entries = fs.readdirSync(cur.abs, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const e of entries) {
      const rel = cur.rel ? `${cur.rel}/${e.name}` : e.name;
      if (e.isDirectory()) {
        if (SKIPPED_DIRS.has(e.name) || SKIPPED_DIRS.has(e.name.toLowerCase())) continue;
        if (/^(src\/)?(services|workers|prisma|migrations)$/.test(rel)) {
          complexPath = true;
          domainSet.add('app');
        } else if (/^(src\/)?game$/.test(rel)) {
          complexPath = true;
          domainSet.add('game');
        } else if (/^(src\/)?(video|compositions)$/.test(rel)) {
          domainSet.add('video');
        }
        queue.push({ abs: path.join(cur.abs, e.name), rel });
      } else if (e.isFile()) {
        const ext = path.extname(e.name).toLowerCase();
        if (SOURCE_EXTS.has(ext)) {
          count += 1;
          if (ext === '.gd' || ext === '.wgsl' || ext === '.glsl') {
            complexPath = true;
            domainSet.add('game');
          }
          if (count > LITE_MAX_FILES) {
            return { sourceFileCount: count, complexPath: true, domainSet };
          }
        }
      }
    }
  }
  return { sourceFileCount: count, complexPath, domainSet };
}

function writeProfileAtomic(rootDir, profile) {
  try {
    const dir = path.join(rootDir, '.pingelo-cache');
    fs.mkdirSync(dir, { recursive: true });
    const marker = path.join(dir, '.gitignore');
    if (!fs.existsSync(marker)) fs.writeFileSync(marker, '*\n', 'utf8');
    const file = path.join(rootDir, PROFILE_CACHE_REL);
    const tmp = `${file}.${process.pid}.${crypto.randomBytes(4).toString('hex')}.tmp`;
    fs.writeFileSync(tmp, `${JSON.stringify(profile, null, 2)}\n`, 'utf8');
    fs.renameSync(tmp, file);
  } catch {
    // Non-blocking cache write.
  }
}

/**
 * Resolves the effective repository profile (`lite` | `standard` | `factory`) in <20ms with
 * manifest-fingerprint caching and atomic `.pingelo-cache/repo-profile.json` persistence.
 */
export function resolveRepoProfile(rootDir, options = {}) {
  const root = path.resolve(rootDir || process.cwd());
  const env = options.env || process.env;
  const now = options.now ?? Date.now();
  const writeCache = options.writeCache !== false;
  const envOverride = VALID_PROFILES.has(env.PINGELO_EXECUTION_MODE) ? env.PINGELO_EXECUTION_MODE : null;
  const fingerprint = computeManifestFingerprint(root);
  const configuredProfile = readConfiguredProfile(root);
  const activePlan = findActivePlan(root);

  if (!options.forceRecompute) {
    const cached = readJsonSafe(path.join(root, PROFILE_CACHE_REL));
    if (
      cached &&
      cached.version === 1 &&
      cached.fingerprint === fingerprint &&
      typeof cached.computedAt === 'number' &&
      now - cached.computedAt < PROFILE_TTL_MS &&
      now - cached.computedAt >= -60_000 &&
      cached.configuredProfile === configuredProfile &&
      cached.hasActivePlan === activePlan.active &&
      VALID_PROFILES.has(cached.effectiveProfile)
    ) {
      if (envOverride && envOverride !== cached.effectiveProfile) {
        return { ...cached, effectiveProfile: envOverride };
      }
      return cached;
    }
  }

  const signals = [];
  const domainSet = new Set();
  let complex = false;

  for (const dir of COMPLEX_DIRS) {
    if (fs.existsSync(path.join(root, dir))) {
      complex = true;
      signals.push(`dir:${dir}`);
      if (dir === 'src/game') domainSet.add('game');
      else domainSet.add('app');
    }
  }
  for (const f of COMPLEX_FILES) {
    if (fs.existsSync(path.join(root, f))) {
      complex = true;
      signals.push(`file:${f}`);
      if (f === 'project.godot') domainSet.add('game');
      else domainSet.add('video');
    }
  }
  try {
    for (const name of fs.readdirSync(root)) {
      if (name.endsWith('.uproject')) {
        complex = true;
        signals.push(`file:${name}`);
        domainSet.add('game');
      }
    }
  } catch {
    // Ignore unreadable root.
  }

  const pkg = readJsonSafe(path.join(root, 'package.json'));
  if (pkg) {
    const deps = Object.keys({ ...pkg.dependencies, ...pkg.devDependencies });
    for (const d of deps) {
      if (/^(next|react|vue|svelte|astro|express|fastify|hono)$/.test(d)) {
        domainSet.add('app');
        signals.push(`package.json:${d}`);
      } else if (/^(three|phaser|pixi(\.js|js)?|babylonjs)$|^@(pixi|babylonjs|react-three)\//.test(d)) {
        domainSet.add('game');
        signals.push(`package.json:${d}`);
      } else if (/^(remotion|@remotion\/.*)$/.test(d)) {
        domainSet.add('video');
        signals.push(`package.json:${d}`);
      }
    }
  }

  const scan = scanSources(root);
  if (scan.complexPath || scan.sourceFileCount > LITE_MAX_FILES) complex = true;
  for (const d of scan.domainSet) domainSet.add(d);
  if (domainSet.size === 0) domainSet.add('app');

  const structuralProfile = complex ? 'standard' : 'lite';
  const baseEffective = configuredProfile !== 'auto'
    ? configuredProfile
    : activePlan.active ? 'factory' : structuralProfile;

  const profile = {
    version: 1,
    computedAt: now,
    source: 'detect-profile',
    configuredProfile,
    structuralProfile,
    effectiveProfile: baseEffective,
    hasActivePlan: activePlan.active,
    sourceFileCount: scan.sourceFileCount,
    domains: [...domainSet],
    signals: [...new Set(signals)].sort().slice(0, 20),
    fingerprint,
  };

  if (writeCache) writeProfileAtomic(root, profile);
  if (envOverride) return { ...profile, effectiveProfile: envOverride };
  return profile;
}
