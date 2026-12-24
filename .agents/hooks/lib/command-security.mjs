// Execution security checks: destructive commands (ALWAYS block) and dependency guard (plan.json allowedDependencies).
// Zero external dependencies (Node.js 20+).
import fs from 'node:fs';
import path from 'node:path';
import { findActivePlan, resolveRepoProfile } from './detect-profile.mjs';

const DESTRUCTIVE_PATTERNS = [
  { id: 'rm-root', re: /\brm\s+(?:-[a-zA-Z]*r[a-zA-Z]*f|-[a-zA-Z]*f[a-zA-Z]*r|-r\s+-f|-f\s+-r)\s+(?:\/(?:\s|$|[;&|])|\.(?:\/)?(?:\s|$|[;&|])|~(?:\/)?(?:\s|$|[;&|])|\*(?:\s|$|[;&|]))/i, label: 'rm -rf on root or repo directory' },
  { id: 'ps-remove-item', re: /\bRemove-Item\b(?=[^\n|;]*-Recurse)(?=[^\n|;]*-Force)[^\n|;]*(?:\s['"]?(?:\.|\/|\\|[A-Za-z]:\\)['"]?(?:\s|$|[;&|]))/i, label: 'Remove-Item -Recurse -Force on root or repo directory' },
  { id: 'git-reset-hard', re: /\bgit\s+(?:-[Cc]\s+\S+\s+)*reset\s+--hard\b/i, label: 'git reset --hard' },
  { id: 'git-clean-fdx', re: /\bgit\s+(?:-[Cc]\s+\S+\s+)*clean\s+-[a-zA-Z]*f[a-zA-Z]*d[a-zA-Z]*x|\bgit\s+(?:-[Cc]\s+\S+\s+)*clean\s+-[a-zA-Z]*x[a-zA-Z]*f[a-zA-Z]*d|\bgit\s+(?:-[Cc]\s+\S+\s+)*clean\s+-[a-zA-Z]*d[a-zA-Z]*f[a-zA-Z]*x/i, label: 'git clean -fdx' },
  { id: 'git-push-force-main', re: /\bgit\s+(?:-[Cc]\s+\S+\s+)*push\b[^\n|;]*(?:--force(?:-with-lease)?|\s-f\b)[^\n|;]*\b(?:main|master)\b|\bgit\s+(?:-[Cc]\s+\S+\s+)*push\b[^\n|;]*\b(?:main|master)\b[^\n|;]*(?:--force(?:-with-lease)?|\s-f\b)/i, label: 'git push --force to main/master' },
  { id: 'sql-drop-table', re: /\bDROP\s+(?:TABLE|DATABASE|SCHEMA)\b/i, label: 'SQL DROP TABLE/DATABASE' },
  { id: 'sql-truncate', re: /\bTRUNCATE\s+TABLE\b/i, label: 'SQL TRUNCATE TABLE' },
  { id: 'prisma-reset', re: /\bprisma\s+migrate\s+reset\b[^\n|;]*--force\b/i, label: 'prisma migrate reset --force' },
];

export function detectDestructiveCommand(command) {
  const cmd = String(command || '').trim();
  if (!cmd) return null;
  for (const rule of DESTRUCTIVE_PATTERNS) {
    if (rule.re.test(cmd)) return rule;
  }
  return null;
}

/** Strips version specifiers (`zod@^3.22` -> `zod`, `@scope/pkg@1.0` -> `@scope/pkg`, `requests>=2` -> `requests`). */
export function normalizePackageName(raw) {
  const cleaned = String(raw || '').trim().replace(/^['"]|['"]$/g, '');
  if (!cleaned || cleaned.startsWith('-')) return null;
  if (cleaned.startsWith('@')) {
    const secondAt = cleaned.indexOf('@', 1);
    return (secondAt > 0 ? cleaned.slice(0, secondAt) : cleaned).toLowerCase();
  }
  return cleaned.split(/[@=<>!~[\]]/)[0].toLowerCase() || null;
}

/** Extracts newly added package names from package-manager shell commands. */
export function extractAddedPackagesFromShell(command) {
  const cmd = String(command || '').trim();
  if (!cmd) return [];
  const pkgs = [];
  const patterns = [
    /\b(?:pnpm|yarn|bun)\s+add\s+([^\n;&|]+)/gi,
    /\bnpm\s+(?:install|i|add)\s+([^\n;&|]+)/gi,
    /\bpip3?\s+install\s+([^\n;&|]+)/gi,
    /\buv\s+add\s+([^\n;&|]+)/gi,
    /\bcargo\s+add\s+([^\n;&|]+)/gi,
  ];
  for (const re of patterns) {
    let m;
    while ((m = re.exec(cmd)) !== null) {
      const tokens = m[1].trim().split(/\s+/);
      let skipNext = false;
      for (const tok of tokens) {
        if (skipNext) {
          skipNext = false;
          continue;
        }
        if (/^(?:-r|--requirement|-c|--constraint|-e|--editable|-i|--index-url|--extra-index-url|-F|--features|--registry)$/.test(tok)) {
          skipNext = true;
          continue;
        }
        if (tok.startsWith('-')) continue;
        if (tok === '.' || tok.startsWith('./') || tok.startsWith('../')) continue;
        const name = normalizePackageName(tok);
        if (name) pkgs.push(name);
      }
    }
  }
  return [...new Set(pkgs)];
}

/** Extracts newly added dependencies when editing package.json / Cargo.toml / pyproject.toml / requirements.txt. */
export function extractAddedPackagesFromManifestWrite(projectRoot, relPath, payload) {
  const base = path.posix.basename(String(relPath || '').replace(/\\/g, '/')).toLowerCase();
  const input = payload?.tool_input || payload?.toolInput || payload?.input || payload?.arguments || {};
  const newContent = input.content ?? input.contents ?? input.CodeContent ?? input.file_text;
  const edits = Array.isArray(input.edits) ? input.edits : Array.isArray(input.ReplacementChunks) ? input.ReplacementChunks : null;
  const abs = path.join(projectRoot, relPath);
  const existing = fs.existsSync(abs) ? fs.readFileSync(abs, 'utf8') : '';

  const added = [];
  if (base === 'package.json') {
    const parseDeps = (text) => {
      try {
        const obj = JSON.parse(text);
        return new Set(Object.keys({ ...obj.dependencies, ...obj.devDependencies, ...obj.optionalDependencies }).map((k) => k.toLowerCase()));
      } catch {
        return null;
      }
    };
    const oldSet = parseDeps(existing) || new Set();
    let candidateText = typeof newContent === 'string' ? newContent : existing;
    if (typeof newContent !== 'string') {
      const chunks = edits || [input];
      for (const ch of chunks) {
        const oldStr = ch.old_string ?? ch.oldString ?? ch.old_str ?? ch.TargetContent ?? '';
        const newStr = ch.new_string ?? ch.newString ?? ch.new_str ?? ch.ReplacementContent ?? '';
        if (oldStr && candidateText.includes(oldStr)) candidateText = candidateText.replace(oldStr, newStr);
      }
    }
    const newSet = parseDeps(candidateText);
    if (newSet) {
      for (const pkg of newSet) if (!oldSet.has(pkg)) added.push(pkg);
    }
  } else if (/^requirements.*\.txt$/.test(base)) {
    const parseReq = (t) => new Set(
      String(t || '').split(/\r?\n/).map((l) => l.replace(/#.*$/, '').trim()).filter((l) => l && !l.startsWith('-'))
        .map(normalizePackageName).filter(Boolean),
    );
    const oldSet = parseReq(existing);
    const text = typeof newContent === 'string' ? newContent : String(input.new_string ?? input.newString ?? input.ReplacementContent ?? '');
    for (const pkg of parseReq(text)) if (!oldSet.has(pkg)) added.push(pkg);
  }
  return [...new Set(added)];
}

export function loadAllowedDependencies(projectRoot) {
  const { active, plan } = findActivePlan(projectRoot);
  if (active && Array.isArray(plan?.allowedDependencies)) {
    return {
      hasPlan: true,
      allowed: new Set(plan.allowedDependencies.map((d) => normalizePackageName(d)).filter(Boolean)),
    };
  }
  // Also check inactive plan.json if present for explicit allowlist.
  for (const rel of ['plan.json', '.pingelo/plan.json']) {
    try {
      const parsed = JSON.parse(fs.readFileSync(path.join(projectRoot, rel), 'utf8'));
      if (parsed && Array.isArray(parsed.allowedDependencies)) {
        return {
          hasPlan: true,
          allowed: new Set(parsed.allowedDependencies.map((d) => normalizePackageName(d)).filter(Boolean)),
        };
      }
    } catch {
      // No plan.
    }
  }
  return { hasPlan: false, allowed: new Set() };
}

/**
 * Evaluates shell or manifest write events for destructive commands and dependency guard.
 * Returns null (allow), { action: 'block', reason }, or { action: 'warn', reason }.
 */
export function evaluateCommandSecurity(ev, env = process.env) {
  const input = ev.payload?.tool_input || ev.payload?.toolInput || ev.payload?.input || ev.payload?.arguments || {};
  const rawCmd = input.command ?? input.CommandLine ?? input.commandLine ?? input.cmd ?? ev.payload?.command ?? '';
  const command = Array.isArray(rawCmd) ? rawCmd.join(' ') : String(rawCmd || '').trim();
  const isShell = ev.toolKind === 'shell' || Boolean(command && !ev.paths.length);

  // 1. Destructive command barrier: ALWAYS block across lite, standard and factory.
  if (isShell && command) {
    const destructive = detectDestructiveCommand(command);
    if (destructive && env.PINGELO_ALLOW_DESTRUCTIVE !== '1') {
      return {
        action: 'block',
        kind: 'destructive',
        reason: `BLOCKED [destructive-command]: "${destructive.label}" is forbidden by pingelo security policy. If you truly intend this destructive action, re-run with PINGELO_ALLOW_DESTRUCTIVE=1.`,
      };
    }
  }

  // 2. Dependency guard: profile-driven (lite=off, standard=warn, factory=block), overridable by PINGELO_DEP_GUARD_MODE.
  const profile = resolveRepoProfile(ev.projectRoot, { env, writeCache: false });
  const envDepMode = ['off', 'warn', 'block'].includes(env.PINGELO_DEP_GUARD_MODE) ? env.PINGELO_DEP_GUARD_MODE : null;
  const depMode = envDepMode || (profile.effectiveProfile === 'factory' ? 'block' : profile.effectiveProfile === 'standard' ? 'warn' : 'off');
  if (depMode === 'off') return null;

  let addedPkgs = [];
  if (isShell && command) {
    addedPkgs = extractAddedPackagesFromShell(command);
  } else if (ev.toolKind === 'write' && ev.paths.length > 0) {
    for (const p of ev.paths) {
      const rel = path.isAbsolute(p) ? path.relative(ev.projectRoot, p).replace(/\\/g, '/') : String(p).replace(/\\/g, '/');
      addedPkgs.push(...extractAddedPackagesFromManifestWrite(ev.projectRoot, rel, ev.payload));
    }
    addedPkgs = [...new Set(addedPkgs)];
  }
  if (addedPkgs.length === 0) return null;

  const { allowed } = loadAllowedDependencies(ev.projectRoot);
  const unauthorized = addedPkgs.filter((p) => !allowed.has(p));
  if (unauthorized.length === 0) return null;

  const label = depMode === 'block' ? 'BLOCKED' : 'WARNING';
  const reason = `${label} [dependency-guard | profile=${profile.effectiveProfile}]: Unapproved package(s): ${unauthorized.join(', ')}. Add them to "allowedDependencies" in plan.json before installing.`;
  return { action: depMode, kind: 'dependency', unauthorized, reason };
}
