import fs from 'node:fs';
import path from 'node:path';

export const BEGIN_MARK = '<!-- BEGIN AGENT-SKILLS -->';
export const END_MARK = '<!-- END AGENT-SKILLS -->';
export const GIT_BEGIN = '# BEGIN AGENT-SKILLS-HOOK';
export const GIT_END = '# END AGENT-SKILLS-HOOK';
const HOOK_SIG = '.agents/hooks/';
const PINGELO_GUARD = 'node ".agents/hooks/pingelo-mcp-guard.mjs"';
const CMD_SEC_GUARD = 'node ".agents/hooks/command-security-guard.mjs"';
const STOP_GUARD = 'node ".agents/hooks/pingelo-stop-guard.mjs"';

function readJsonSafe(file) {
  if (!fs.existsSync(file)) return {};
  return JSON.parse(fs.readFileSync(file, 'utf8'));
}

function writeJson(file, obj) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(obj, null, 2) + '\n', 'utf8');
}

export function upsertDelimitedBlock(file, blockBody) {
  const block = `${BEGIN_MARK}\n${blockBody.trim()}\n${END_MARK}`;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  if (!fs.existsSync(file)) {
    fs.writeFileSync(file, block + '\n', 'utf8');
    return;
  }
  const cur = fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
  const re = new RegExp(`${BEGIN_MARK}[\\s\\S]*?${END_MARK}`, 'm');
  const next = re.test(cur) ? cur.replace(re, block) : `${cur.trimEnd()}\n\n${block}\n`;
  fs.writeFileSync(file, next, 'utf8');
}

export function removeDelimitedBlock(file) {
  if (!fs.existsSync(file)) return;
  const cur = fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
  const re = new RegExp(`\\n*${BEGIN_MARK}[\\s\\S]*?${END_MARK}\\n*`, 'm');
  if (!re.test(cur)) return;
  const next = cur.replace(re, '\n').trim();
  fs.writeFileSync(file, next ? next + '\n' : '', 'utf8');
}

export function buildAgentBlock(manifest) {
  const lines = [
    '## Deterministic Agent Skills Compliance (`.agents/hooks/`)',
    '',
    'Blocking `Read-Before-Write` and static rule enforcement is active via `.agents/hooks/`.',
    'Read the `requiredReads` for `global` + the target domain before editing any file:',
    '',
  ];
  for (const [dom, cfg] of Object.entries(manifest.domains || {})) {
    lines.push(`- **${dom}**: ${(cfg.requiredReads || []).map((r) => `\`${r}\``).join(', ')}`);
  }
  lines.push(
    '',
    '### Persistent Agent Memory (`.agents/memory/`)',
    '- Index: `.agents/memory/MEMORY.md` (`<= 150` lines) -> links to `.agents/memory/topics/*.md` | Handoff: `.agents/local/HANDOFF.md`.',
    '- Protocol (required before editing memory): `.agents/skills/memory-protocol/SKILL.md`.',
    '',
    '### Code Exploration',
    '- Before exploring an unfamiliar area, searching the whole repository or refactoring exported symbols: `.agents/skills/pingelo-mcp/SKILL.md`.',
    '',
    '### Low-Noise Builds & Docker Dev-Loop',
    '- Wrap noisy build/test commands with `node .agents/scripts/pingelo-exec.mjs -- <cmd>` (strips ANSI/progress noise, redacts secrets, saves `.pingelo-cache/logs/*.raw.log`).',
    '- Prefer low-noise native flags (`vitest run --reporter=dot`, `pytest -q --tb=short`, `cargo test -q`, `docker compose logs --tail=60 --since=2m --no-log-prefix`) and `compose.override.yml` (`develop.watch`) over full container rebuilds; see `.agents/skills/reframe-app/references/docker-dev-loop.md`.',
    '',
    'Verify manually: `node .agents/hooks/audit-rules.mjs --changed`',
  );
  return lines.join('\n');
}

function isOwnedHookEntry(entry) {
  return JSON.stringify(entry || '').includes(HOOK_SIG);
}

function mergeHookList(existingList = [], newEntries = []) {
  const kept = (Array.isArray(existingList) ? existingList : []).filter((e) => !isOwnedHookEntry(e));
  return [...kept, ...newEntries];
}

function stripOwnedHooks(hooksObj = {}) {
  const out = {};
  for (const [ev, list] of Object.entries(hooksObj)) {
    if (!Array.isArray(list)) {
      out[ev] = list;
      continue;
    }
    const kept = list.filter((e) => !isOwnedHookEntry(e));
    if (kept.length > 0) out[ev] = kept;
  }
  return out;
}

export function configureClaude(targetDir, manifest, uninstall = false) {
  const settingsFile = path.join(targetDir, '.claude', 'settings.json');
  const claudeMd = path.join(targetDir, 'CLAUDE.md');
  if (uninstall) {
    removeDelimitedBlock(claudeMd);
    if (fs.existsSync(settingsFile)) {
      const data = readJsonSafe(settingsFile);
      data.hooks = stripOwnedHooks(data.hooks || {});
      if (Object.keys(data.hooks).length === 0) delete data.hooks;
      writeJson(settingsFile, data);
    }
    return;
  }
  const data = readJsonSafe(settingsFile);
  data.hooks = data.hooks || {};
  data.hooks.SessionStart = mergeHookList(data.hooks.SessionStart, [
    { hooks: [{ type: 'command', command: 'node ".agents/hooks/session-start.mjs"' }] },
  ]);
  data.hooks.PreToolUse = mergeHookList(data.hooks.PreToolUse, [
    {
      matcher: 'Edit|Write|MultiEdit|NotebookEdit',
      hooks: [{ type: 'command', command: 'node ".agents/hooks/gate-reads.mjs"' }],
    },
    {
      matcher: 'Bash|PowerShell',
      hooks: [
        { type: 'command', command: 'node ".agents/hooks/heavy-command-guard.mjs"' },
        { type: 'command', command: CMD_SEC_GUARD },
      ],
    },
    {
      matcher: 'Read|Grep|Bash|PowerShell',
      hooks: [{ type: 'command', command: PINGELO_GUARD }],
    },
  ]);
  data.hooks.PostToolUse = mergeHookList(data.hooks.PostToolUse, [
    {
      matcher: 'Read',
      hooks: [{ type: 'command', command: 'node ".agents/hooks/track-reads.mjs"' }],
    },
  ]);
  data.hooks.PreCompact = mergeHookList(data.hooks.PreCompact, [
    { hooks: [{ type: 'command', command: 'node ".agents/hooks/pre-compact.mjs"' }] },
  ]);
  data.hooks.Stop = mergeHookList(data.hooks.Stop, [
    { hooks: [{ type: 'command', command: 'node ".agents/hooks/audit-rules.mjs" --changed --hook' }] },
    { hooks: [{ type: 'command', command: STOP_GUARD }] },
  ]);
  writeJson(settingsFile, data);
  upsertDelimitedBlock(claudeMd, buildAgentBlock(manifest));
}

export function configureGemini(targetDir, manifest, uninstall = false) {
  const settingsFile = path.join(targetDir, '.gemini', 'settings.json');
  const geminiMd = path.join(targetDir, '.gemini', 'GEMINI.md');
  if (uninstall) {
    removeDelimitedBlock(geminiMd);
    if (fs.existsSync(settingsFile)) {
      const data = readJsonSafe(settingsFile);
      data.hooks = stripOwnedHooks(data.hooks || {});
      if (Object.keys(data.hooks).length === 0) delete data.hooks;
      writeJson(settingsFile, data);
    }
    return;
  }
  const data = readJsonSafe(settingsFile);
  data.hooks = data.hooks || {};
  data.hooks.SessionStart = mergeHookList(data.hooks.SessionStart, [
    { hooks: [{ type: 'command', command: 'node ".agents/hooks/session-start.mjs"' }] },
  ]);
  data.hooks.BeforeTool = mergeHookList(data.hooks.BeforeTool, [
    {
      matcher: 'write_file|write_to_file|replace|replace_file_content|multi_replace_file_content|edit_file',
      hooks: [{ type: 'command', command: 'node ".agents/hooks/gate-reads.mjs"' }],
    },
    {
      matcher: 'run_shell_command|run_command',
      hooks: [
        { type: 'command', command: 'node ".agents/hooks/heavy-command-guard.mjs"' },
        { type: 'command', command: CMD_SEC_GUARD },
      ],
    },
    {
      matcher: 'read_file|read_many_files|view_file|grep_search|search_file_content|run_shell_command|run_command',
      hooks: [{ type: 'command', command: PINGELO_GUARD }],
    },
  ]);
  data.hooks.AfterTool = mergeHookList(data.hooks.AfterTool, [
    {
      matcher: 'read_file|view_file|read_many_files',
      hooks: [{ type: 'command', command: 'node ".agents/hooks/track-reads.mjs"' }],
    },
  ]);
  data.hooks.AfterAgent = mergeHookList(data.hooks.AfterAgent, [
    { hooks: [{ type: 'command', command: STOP_GUARD }] },
  ]);
  writeJson(settingsFile, data);
  upsertDelimitedBlock(geminiMd, buildAgentBlock(manifest));
}

export function configureCursor(targetDir, manifest, uninstall = false) {
  const ruleFile = path.join(targetDir, '.cursor', 'rules', '00-agent-skills.mdc');
  const hooksFile = path.join(targetDir, '.cursor', 'hooks.json');
  if (uninstall) {
    if (fs.existsSync(ruleFile)) fs.unlinkSync(ruleFile);
    if (fs.existsSync(hooksFile)) {
      const data = readJsonSafe(hooksFile);
      data.hooks = stripOwnedHooks(data.hooks || {});
      writeJson(hooksFile, data);
    }
    return;
  }
  fs.mkdirSync(path.dirname(ruleFile), { recursive: true });
  const mdc = [
    '---',
    'description: Mandatory deterministic compliance layer (.agents/hooks/) for all project domains.',
    'alwaysApply: true',
    '---',
    '',
    buildAgentBlock(manifest),
    '',
  ].join('\n');
  fs.writeFileSync(ruleFile, mdc, 'utf8');

  const data = readJsonSafe(hooksFile);
  data.version = data.version || 1;
  data.hooks = data.hooks || {};
  data.hooks.preToolUse = mergeHookList(data.hooks.preToolUse, [
    { command: 'node ".agents/hooks/gate-reads.mjs"' },
    { command: PINGELO_GUARD },
  ]);
  data.hooks.beforeShellExecution = mergeHookList(data.hooks.beforeShellExecution, [
    { command: 'node ".agents/hooks/heavy-command-guard.mjs"' },
    { command: CMD_SEC_GUARD },
    { command: PINGELO_GUARD },
  ]);
  data.hooks.postToolUse = mergeHookList(data.hooks.postToolUse, [
    { command: 'node ".agents/hooks/track-reads.mjs"' },
  ]);
  data.hooks.afterFileEdit = mergeHookList(data.hooks.afterFileEdit, [
    { command: 'node ".agents/hooks/audit-rules.mjs" --changed --hook' },
  ]);
  data.hooks.stop = mergeHookList(data.hooks.stop, [
    { command: STOP_GUARD },
  ]);
  writeJson(hooksFile, data);
}

export function configureGitPreCommit(targetDir, uninstall = false) {
  const gitHooksDir = path.join(targetDir, '.git', 'hooks');
  const huskyHook = path.join(targetDir, '.husky', 'pre-commit');
  const hookPath = fs.existsSync(huskyHook) ? huskyHook : path.join(gitHooksDir, 'pre-commit');
  if (!fs.existsSync(path.dirname(hookPath))) return;

  const snippet = `${GIT_BEGIN}\nnode ".agents/hooks/audit-rules.mjs" --staged || exit 1\n${GIT_END}`;
  if (uninstall) {
    if (!fs.existsSync(hookPath)) return;
    const cur = fs.readFileSync(hookPath, 'utf8').replace(/\r\n/g, '\n');
    const re = new RegExp(`\\n*${GIT_BEGIN}[\\s\\S]*?${GIT_END}\\n*`, 'm');
    const next = cur.replace(re, '\n').trim();
    if (!next || next === '#!/bin/sh') fs.unlinkSync(hookPath);
    else fs.writeFileSync(hookPath, next + '\n', { encoding: 'utf8', mode: 0o755 });
    return;
  }

  if (!fs.existsSync(hookPath)) {
    fs.writeFileSync(hookPath, `#!/bin/sh\n${snippet}\n`, { encoding: 'utf8', mode: 0o755 });
    return;
  }
  const cur = fs.readFileSync(hookPath, 'utf8').replace(/\r\n/g, '\n');
  const re = new RegExp(`${GIT_BEGIN}[\\s\\S]*?${GIT_END}`, 'm');
  const next = re.test(cur) ? cur.replace(re, snippet) : `${cur.trimEnd()}\n\n${snippet}\n`;
  fs.writeFileSync(hookPath, next, { encoding: 'utf8', mode: 0o755 });
}
