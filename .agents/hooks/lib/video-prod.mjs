// Read-Before-Write step for video-as-code: a new composition, spec or render script, or a large edit of one, needs
// `video-prod` read once per session. Small edits, other files and projects without the skill always pass.
//
// PINGELO_VIDEO_PROD_MODE=block|warn|off   default block
// PINGELO_VIDEO_PROD_MIN_LINES=<n>         new or modified lines that make an edit large, default 25
// PINGELO_SKIP_VIDEO_PROD=1                explicit bypass
import path from 'node:path';
import { isAppProject } from './app-reframe.mjs';
import { gameSignals } from './game-reframe.mjs';
import { ancestorDirs, listNames, npmDependencies, TEST_FILE } from './reframe-core.mjs';

const EXTENSIONS = new Set(['.ts', '.tsx', '.js', '.jsx', '.mjs', '.cjs', '.py', '.json', '.srt', '.vtt', '.ass', '.sh', '.ps1']);
const SPEC_FILE = /^video\.spec(\.[\w-]+)?\.json$/i;
const REMOTION_CONFIG = /^remotion\.config\.[cm]?[jt]s$/i;
const TOOL_CONFIG = /^(package|tsconfig[\w.-]*)\.json$|\.d\.ts$/i;

function videoSignals(projectRoot, rel) {
  let remotion = false;
  let spec = false;
  let packageDir = '.';
  for (const dir of ancestorDirs(rel)) {
    const abs = path.join(projectRoot, dir);
    const names = listNames(abs);
    if (names.includes('package.json')) {
      if (packageDir === '.') packageDir = dir;
      if (npmDependencies(path.join(abs, 'package.json')).some((d) => /^(remotion$|@remotion\/)/.test(d))) remotion = true;
    }
    if (names.some((n) => REMOTION_CONFIG.test(n))) remotion = true;
    if (names.some((n) => SPEC_FILE.test(n))) spec = true;
  }
  return { remotion, any: remotion || spec, inside: packageDir === '.' ? rel : rel.slice(packageDir.length + 1) };
}

export function isVideoFile(projectRoot, rel) {
  if (path.isAbsolute(rel) || rel.startsWith('../')) return false;
  const base = path.posix.basename(rel);
  // Before the test filter: "video.spec.json" looks like a test file.
  if (SPEC_FILE.test(base) || REMOTION_CONFIG.test(base)) return true;
  if (TEST_FILE.test(rel) || TOOL_CONFIG.test(base) || !EXTENSIONS.has(path.posix.extname(base).toLowerCase())) return false;

  const signals = videoSignals(projectRoot, rel);
  const { inside } = signals;
  if (/^(src\/)?game\//i.test(inside)) return false;
  if (/^(src\/)?(video|compositions)\//i.test(inside)) return true;

  // Names that apps and games also use for other things: there they need a sign that the project makes videos.
  if (/^renders\/|^scripts\/(render|video)/i.test(inside) || /^timeline[^/]*\.json$/i.test(base)) {
    return signals.any || !(gameSignals(projectRoot, rel).game || isAppProject(projectRoot, rel));
  }
  if (!signals.any) return false;
  if (/(^|\/)compositions\//i.test(rel) || /^(Root|Video)\.[jt]sx?$/.test(base)) return true;
  if (!/(^|\/)scenes\//i.test(rel)) return false;
  // Games have scenes too. Remotion with three.js is a video; with an engine or a game folder, `scenes/` is the game's.
  const { game, engine } = gameSignals(projectRoot, rel);
  return !game || (signals.remotion && !engine);
}

/** Sections of the lexicon for a video path. */
export function videoAnchor(rel) {
  const base = path.posix.basename(rel);
  if (SPEC_FILE.test(base)) return '#hooks-retention';
  if (/^(audio|voice|transcript)/i.test(base)) return '#audio-mastering + #pacing-editing';
  if (/^(capture|blender|render|remotion\.config)/i.test(base) || /(^|\/)(renders\/|scripts\/video)/i.test(rel)) return '#backends-pipeline';
  if (/^(captions?|subtitles?)/i.test(base) || /(^|\/)(scenes|compositions)\//i.test(rel)) return '#motion-typography + #safe-zones-formats';
  if (/^timeline/i.test(base)) return '#pacing-editing';
  return '#hooks-retention';
}

export const VIDEO_DOMAIN = {
  name: 'video-prod',
  skill: '.agents/skills/video-prod/SKILL.md',
  lexicon: '.agents/skills/video-prod/references/video-craft-lexicon.md',
  env: { mode: 'PINGELO_VIDEO_PROD_MODE', minLines: 'PINGELO_VIDEO_PROD_MIN_LINES', skip: 'PINGELO_SKIP_VIDEO_PROD' },
  isOwnFile: isVideoFile,
  anchorFor: videoAnchor,
};
