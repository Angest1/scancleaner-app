// Read-Before-Write step for web, SaaS and backend projects: a new product file or a large edit needs `reframe-app` read
// once per session. craft-router.mjs keeps video and gameplay files away from this step.
//
// PINGELO_APP_REFRAME_MODE=block|warn|off   default block
// PINGELO_APP_REFRAME_MIN_LINES=<n>         new or modified lines that make an edit large, default 25
// PINGELO_SKIP_REFRAME_APP=1                explicit bypass
import path from 'node:path';
import { gameSignals } from './game-reframe.mjs';
import { ancestorDirs, listNames, nameWords, npmDependencies, readText, TEST_FILE } from './reframe-core.mjs';

export const APP_SKILL = '.agents/skills/reframe-app/SKILL.md';
export const APP_LEXICON = '.agents/skills/reframe-app/references/app-craft-lexicon.md';

const UI_EXTENSIONS = new Set(['.tsx', '.jsx', '.vue', '.svelte']);
const CODE_EXTENSIONS = new Set([
  ...UI_EXTENSIONS, '.ts', '.js', '.mjs', '.cjs', '.astro', '.py', '.rs', '.go', '.rb', '.php', '.java', '.kt', '.cs', '.sql', '.prisma',
]);
const STATIC_CONFIG = /\.config\.[^/.]+$|\.d\.ts$/i;

const [SPEED, CLARITY] = ['#perceived-speed', '#ux-clarity'];
const [RESILIENCE, CORRECTNESS, DATA, SECURITY] = ['#resilience', '#distributed-correctness', '#data-api', '#observability-security'];
const UI_DIRS = { components: CLARITY, features: CLARITY, app: SPEED, pages: SPEED, hooks: SPEED, stores: SPEED };
const BACKEND_DIRS = {
  api: RESILIENCE, routes: RESILIENCE, routers: RESILIENCE, services: RESILIENCE, controllers: RESILIENCE,
  workers: CORRECTNESS, jobs: CORRECTNESS, queue: CORRECTNESS, queues: CORRECTNESS, billing: CORRECTNESS,
  db: DATA, prisma: DATA, migrations: DATA, repositories: DATA,
  auth: SECURITY, middleware: SECURITY, security: SECURITY,
};
// First word of the file name. Whole words: `auth.ts` and `authGuard.ts`, not `author.ts`.
const FILE_WORDS = {
  middleware: SECURITY, auth: SECURITY, authentication: SECURITY, authorization: SECURITY,
  billing: CORRECTNESS, queue: CORRECTNESS, queues: CORRECTNESS,
};
const lookup = (map, key) => (Object.hasOwn(map, key) ? map[key] : null);

const NPM_APP_DEP = /^(next|react|vue|svelte|astro|express|fastify|hono)$/;
const PYTHON_APP_DEP = /(^\s*|["'])(fastapi|django|flask|celery)(?=[\s"'[=<>~!;,]|$)/im;
const CARGO_APP_DEP = /^\s*(\[(?:[\w.'"()-]+\.)?dependencies\.)?"?(axum|actix[\w-]*|tonic)"?\s*[\].=]/m;
const MANIFEST = /^(package\.json|pyproject\.toml|requirements.*\.txt|Cargo\.toml|go\.mod|composer\.json|Gemfile|pom\.xml|build\.gradle.*|.*\.(csproj|sln))$/;

/** Section of the lexicon for a product path, or null when the path is not product code. */
export function appAnchor(rel) {
  const ext = path.posix.extname(rel).toLowerCase();
  if (!CODE_EXTENSIONS.has(ext)) return null;
  // The folder closest to the file decides: `app/api/orders.py` is an API, not a page.
  const dirs = rel.toLowerCase().split('/').slice(0, -1).reverse();
  const nearest = (map) => dirs.map((d) => lookup(map, d)).find(Boolean);
  if (UI_EXTENSIONS.has(ext)) return nearest(UI_DIRS) || SPEED;
  return lookup(FILE_WORDS, nameWords(rel)[0]) || nearest({ ...UI_DIRS, ...BACKEND_DIRS }) || null;
}

export function isAppProject(projectRoot, rel) {
  let framework = false;
  let platform = false;
  let anyManifest = false;
  for (const dir of ancestorDirs(rel)) {
    const abs = path.join(projectRoot, dir);
    const names = listNames(abs);
    const has = (name) => names.includes(name);
    anyManifest ||= names.some((n) => MANIFEST.test(n));
    if (has('package.json') && npmDependencies(path.join(abs, 'package.json')).some((d) => NPM_APP_DEP.test(d))) framework = true;
    if (names.some((n) => /^(pyproject\.toml|requirements.*\.txt)$/.test(n) && PYTHON_APP_DEP.test(readText(path.join(abs, n))))) framework = true;
    if (has('Cargo.toml') && CARGO_APP_DEP.test(readText(path.join(abs, 'Cargo.toml')))) framework = true;
    if (has('Dockerfile') || has('supabase') || listNames(path.join(abs, 'prisma')).includes('schema.prisma')) platform = true;
  }
  if (framework) return true;
  // Games also have a Dockerfile and `components/` (ECS): there only a web framework counts.
  if (gameSignals(projectRoot, rel).game) return false;
  if (platform) return true;
  // Project from zero, still without a manifest: only paths that are an app by themselves.
  return !anyManifest && (UI_EXTENSIONS.has(path.posix.extname(rel).toLowerCase()) || /(^|\/)(api|routes|routers)\//i.test(rel));
}

export function isAppFile(projectRoot, rel) {
  if (path.isAbsolute(rel) || rel.startsWith('../') || TEST_FILE.test(rel) || STATIC_CONFIG.test(rel)) return false;
  return appAnchor(rel) !== null && isAppProject(projectRoot, rel);
}

export const APP_DOMAIN = {
  name: 'reframe-app',
  skill: APP_SKILL,
  lexicon: APP_LEXICON,
  env: { mode: 'PINGELO_APP_REFRAME_MODE', minLines: 'PINGELO_APP_REFRAME_MIN_LINES', skip: 'PINGELO_SKIP_REFRAME_APP' },
  isOwnFile: isAppFile,
  anchorFor: appAnchor,
};
