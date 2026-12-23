import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const READ_TOOLS = new Set([
  'Read',
  'read',
  'read_file',
  'view_file',
  'read_many_files',
  'ReadFile',
  'ViewFile',
]);

const WRITE_TOOLS = new Set([
  'Edit',
  'Write',
  'MultiEdit',
  'NotebookEdit',
  'StrReplace',
  'write_file',
  'write_to_file',
  'replace',
  'replace_file_content',
  'multi_replace_file_content',
  'edit_file',
  'EditFile',
  'WriteFile',
]);

export function findProjectRoot(startDir = process.cwd()) {
  let cur = path.resolve(startDir);
  while (true) {
    if (fs.existsSync(path.join(cur, '.agents', 'hooks', 'manifest.json'))) {
      return cur;
    }
    const parent = path.dirname(cur);
    if (parent === cur) break;
    cur = parent;
  }
  const here = path.dirname(fileURLToPath(import.meta.url));
  const candidate = path.resolve(here, '..', '..', '..');
  if (fs.existsSync(path.join(candidate, '.agents', 'hooks', 'manifest.json'))) {
    return candidate;
  }
  return path.resolve(startDir);
}

export function loadManifest(projectRoot) {
  const file = path.join(projectRoot, '.agents', 'hooks', 'manifest.json');
  return JSON.parse(fs.readFileSync(file, 'utf8'));
}

export function loadRuleCatalog(projectRoot) {
  const file = path.join(projectRoot, '.agents', 'hooks', 'rule-catalog.json');
  return JSON.parse(fs.readFileSync(file, 'utf8'));
}

export function readStdinJson() {
  if (process.stdin.isTTY) return {};
  try {
    const raw = fs.readFileSync(0, 'utf8').trim();
    if (!raw) return {};
    return JSON.parse(raw);
  } catch {
    return {};
  }
}

export function detectHarness(payload = {}) {
  const ev = String(payload.hook_event_name || payload.event || '').trim();
  if (ev === 'BeforeTool' || ev === 'AfterTool') return 'gemini';
  if (ev === 'preToolUse' || ev === 'postToolUse' || ev === 'afterFileEdit') return 'cursor';
  if (ev === 'PreToolUse' || ev === 'PostToolUse' || ev === 'Stop' || ev === 'SessionStart' || ev === 'PreCompact') {
    if (payload.conversation_id && !payload.session_id) return 'gemini';
    return 'claude';
  }
  if (payload.harness) return String(payload.harness).toLowerCase();
  if (payload.conversation_id && !payload.session_id) return 'gemini';
  return 'cli';
}

export function resolveSessionId(payload = {}, projectRoot = process.cwd()) {
  const direct =
    payload.session_id ||
    payload.sessionId ||
    payload.conversation_id ||
    payload.conversationId ||
    process.env.AGENT_SESSION_ID ||
    process.env.CLAUDE_SESSION_ID ||
    process.env.GEMINI_SESSION_ID;
  if (direct) return String(direct).trim();
  const wsHash = crypto
    .createHash('sha256')
    .update(path.resolve(projectRoot).toLowerCase())
    .digest('hex')
    .slice(0, 12);
  return `ws-${wsHash}-${process.ppid}`;
}

export function classifyTool(toolName) {
  if (!toolName) return 'unknown';
  const name = String(toolName).trim();
  if (READ_TOOLS.has(name)) return 'read';
  if (WRITE_TOOLS.has(name)) return 'write';
  return 'other';
}

export function extractTargetPaths(payload = {}, cliArgs = []) {
  const found = [];
  const input = payload.tool_input || payload.toolInput || payload.input || payload.arguments || {};
  const singleKeys = [
    'file_path',
    'filePath',
    'path',
    'Path',
    'target_file',
    'TargetFile',
    'AbsolutePath',
    'notebook_path',
    'filename',
  ];
  for (const k of singleKeys) {
    if (typeof input[k] === 'string' && input[k].trim()) found.push(input[k].trim());
    if (typeof payload[k] === 'string' && payload[k].trim()) found.push(payload[k].trim());
  }
  const arrayKeys = ['paths', 'files', 'file_paths', 'AbsolutePaths'];
  for (const k of arrayKeys) {
    const arr = input[k] || payload[k];
    if (Array.isArray(arr)) {
      for (const item of arr) {
        if (typeof item === 'string' && item.trim()) found.push(item.trim());
        else if (item && typeof item.path === 'string') found.push(item.path.trim());
      }
    }
  }
  for (const arg of cliArgs) {
    if (arg && !arg.startsWith('-')) found.push(arg);
  }
  return [...new Set(found)];
}

export function parseHookEvent(argv = process.argv.slice(2)) {
  const payload = readStdinJson();
  const projectRoot = payload.cwd ? findProjectRoot(payload.cwd) : findProjectRoot(process.cwd());
  const harness = detectHarness(payload);
  const toolName = payload.tool_name || payload.toolName || payload.tool || '';
  const sessionId = resolveSessionId(payload, projectRoot);
  const paths = extractTargetPaths(payload, argv);
  return {
    payload,
    projectRoot,
    harness,
    toolName,
    toolKind: classifyTool(toolName),
    sessionId,
    paths,
  };
}

export function emitBlock(harness, reason) {
  const decision = harness === 'gemini' ? 'deny' : 'block';
  const out = JSON.stringify({ decision, reason });
  process.stdout.write(out + '\n');
  process.stderr.write(reason + '\n');
  process.exit(2);
}

export function emitContext(harness, message, eventName = 'SessionStart') {
  if (harness === 'claude' || harness === 'gemini') {
    process.stdout.write(
      JSON.stringify({
        continue: true,
        hookSpecificOutput: {
          hookEventName: eventName,
          additionalContext: message,
        },
      }) + '\n',
    );
  } else {
    process.stdout.write(message + '\n');
  }
}
