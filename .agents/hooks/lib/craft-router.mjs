// Decides which craft skill owns a file: video-prod, reframe-game or reframe-app. The first match owns it, also when its
// step is off or its skill is not installed, so one file never asks for two skills or for the wrong one.
import { APP_DOMAIN } from './app-reframe.mjs';
import { GAME_DOMAIN } from './game-reframe.mjs';
import { checkReframe } from './reframe-core.mjs';
import { VIDEO_DOMAIN } from './video-prod.mjs';

// Video goes first: Remotion uses .tsx, and `scenes/` or three.js would send a trailer to the game step.
const DOMAINS = [VIDEO_DOMAIN, GAME_DOMAIN, APP_DOMAIN];

export const ownerOf = (projectRoot, rel) => DOMAINS.find((d) => d.isOwnFile(projectRoot, rel)) ?? null;

export function checkCraftSkill(ev, rel, state, env) {
  const domain = ownerOf(ev.projectRoot, rel);
  return domain && checkReframe(domain, ev, rel, state, env);
}
