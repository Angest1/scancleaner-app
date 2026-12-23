// Read-Before-Write step for game projects: a new gameplay file or a large edit needs `reframe-game` read once per
// session. Small edits, other projects and projects without the skill always pass.
//
// PINGELO_GAME_REFRAME_MODE=block|warn|off   default block
// PINGELO_GAME_REFRAME_MIN_LINES=<n>         new or modified lines that make an edit large, default 25
// PINGELO_SKIP_REFRAME_GAME=1                explicit bypass
import path from 'node:path';
import { ancestorDirs, listNames, nameWords, npmDependencies, readText, TEST_FILE } from './reframe-core.mjs';

export const REFRAME_SKILL = '.agents/skills/reframe-game/SKILL.md';
export const REFRAME_LEXICON = '.agents/skills/reframe-game/references/game-craft-lexicon.md';

const GAME_EXTENSIONS = new Set(['.gd', '.tscn', '.tres', '.glsl', '.wgsl', '.hlsl', '.uproject']);
const CODE_EXTENSIONS = new Set([
  '.ts', '.tsx', '.js', '.jsx', '.mjs', '.cjs', '.rs', '.cs', '.cpp', '.cc', '.h', '.hpp', '.py', '.lua', '.html', '.vue', '.svelte',
]);
const GAME_DIRS = new Set(['game', 'scenes', 'shaders', 'entities', 'systems']);

// Gameplay word in the file name -> section of the lexicon.
const TOPIC_ANCHORS = {
  player: '#movement', movement: '#movement',
  combat: '#combat-juice', enemy: '#combat-juice', enemies: '#combat-juice', horde: '#combat-juice', boss: '#combat-juice',
  weapon: '#combat-juice', projectile: '#combat-juice',
  camera: '#camera', audio: '#audio',
  hud: '#ui-ux-arch', physics: '#ui-ux-arch', ai: '#ui-ux-arch',
};

const NPM_GAME_DEP = /^(three|phaser|pixi(\.js|js)?|babylonjs)$|^@(pixi|babylonjs|react-three)\/|^@dimforge\/rapier/;
const CARGO_GAME_DEP = /^\s*(\[(?:[\w.'"()-]+\.)?dependencies\.)?"?(bevy|rapier)\w*"?\s*[\].=]/m;

export function gameTopic(rel) {
  // Whole words only: "ai" must not match "main" or "email".
  for (const word of nameWords(rel)) {
    const key = [word, word.replace(/s$/, '')].find((w) => Object.hasOwn(TOPIC_ANCHORS, w));
    if (key) return TOPIC_ANCHORS[key];
  }
  return null;
}

export function gameSignals(projectRoot, rel) {
  // `engine`: more than three.js, which videos and web pages also use.
  const signals = { game: false, unityOrUnreal: false, engine: false };
  for (const dir of ancestorDirs(rel)) {
    const abs = path.join(projectRoot, dir);
    const names = listNames(abs);
    const has = (name) => names.includes(name);
    const unreal = names.some((n) => n.endsWith('.uproject'));
    // `Assets` or `Source` alone also exist in ordinary .NET repositories: each engine adds a second marker.
    if (has('project.godot') || (has('Assets') && has('ProjectSettings')) || (has('Source') && unreal)) signals.unityOrUnreal = true;
    if (signals.unityOrUnreal || unreal) signals.engine = true;
    // `game/` and `src/game/` count only at the top of the project or package: `src/api/game/` is not a game. The first
    // file of a new project creates the folder, so the target path counts too.
    if (dir === '.' || has('package.json') || has('Cargo.toml')) {
      const inside = dir === '.' ? rel : rel.slice(dir.length + 1);
      if (/^(src\/)?game\//i.test(inside) || has('game') || listNames(path.join(abs, 'src')).includes('game')) signals.engine = true;
    }
    const deps = has('package.json') ? npmDependencies(path.join(abs, 'package.json')).filter((d) => NPM_GAME_DEP.test(d)) : [];
    if (deps.length > 0) signals.game = true;
    if (deps.some((d) => !/^(three|@react-three\/.*)$/.test(d))) signals.engine = true;
    if (has('Cargo.toml') && CARGO_GAME_DEP.test(readText(path.join(abs, 'Cargo.toml')))) signals.engine = true;
  }
  signals.game ||= signals.engine;
  return signals;
}

export function isGameplayFile(projectRoot, rel) {
  if (path.isAbsolute(rel) || rel.startsWith('../') || TEST_FILE.test(rel)) return false;
  const ext = path.posix.extname(rel).toLowerCase();
  if (GAME_EXTENSIONS.has(ext)) return true;
  if (!CODE_EXTENSIONS.has(ext)) return false;
  const dirs = rel.toLowerCase().split('/').slice(0, -1);
  if (ext !== '.cs' && !dirs.some((d) => GAME_DIRS.has(d)) && !gameTopic(rel)) return false;
  const signals = gameSignals(projectRoot, rel);
  return ext === '.cs' ? signals.unityOrUnreal : signals.game;
}

export const GAME_DOMAIN = {
  name: 'reframe-game',
  skill: REFRAME_SKILL,
  lexicon: REFRAME_LEXICON,
  env: { mode: 'PINGELO_GAME_REFRAME_MODE', minLines: 'PINGELO_GAME_REFRAME_MIN_LINES', skip: 'PINGELO_SKIP_REFRAME_GAME' },
  isOwnFile: isGameplayFile,
  anchorFor: gameTopic,
};
