import fs from 'node:fs';
import path from 'node:path';

const IGNORE_DIRECTIVE_RE = /(?:^|\s)(?:\/\/|\/\*|#|<!--)\s*(?:agent-lint-ignore|design-lint-ignore)\s+([^\r\n*]+)/i;

export function loadDesignExceptions(projectRoot) {
  const candidates = [
    path.join(projectRoot, 'DESIGN.md'),
    path.join(projectRoot, 'docs', 'DESIGN.md'),
  ];
  const allowed = new Set();
  for (const file of candidates) {
    if (!fs.existsSync(file)) continue;
    const text = fs.readFileSync(file, 'utf8');
    // Explicit marker: <!-- agent-lint-allow: rule-id-1, rule-id-2 -->
    for (const m of text.matchAll(/agent-lint-allow\s*:\s*([a-z0-9,\s-]+)/gi)) {
      for (const token of m[1].split(/[,\s]+/)) {
        const id = token.trim().toLowerCase();
        if (id) allowed.add(id);
      }
    }
    // Documented exception lines referencing ui-* or motion-* rule IDs
    for (const line of text.split(/\r?\n/)) {
      if (!/(exception|allow|exempt|override|excepci[oó]n)/i.test(line)) continue;
      for (const m of line.matchAll(/\b((?:ui|motion)-[a-z0-9-]+)\b/g)) {
        allowed.add(m[1]);
      }
    }
  }
  return allowed;
}

export function parseIgnoreDirectives(content, validRuleIds) {
  const lines = String(content).replace(/\r\n/g, '\n').split('\n');
  const suppressedByLine = new Map(); // lineNumber (1-based) -> Set<ruleId>
  const invalidFindings = [];

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    const match = line.match(IGNORE_DIRECTIVE_RE);
    if (!match) continue;
    const prefix = line.slice(0, match.index);
    const singleQuotes = (prefix.match(/'/g) || []).length;
    const doubleQuotes = (prefix.match(/"/g) || []).length;
    if (singleQuotes % 2 === 1 || doubleQuotes % 2 === 1) continue;
    const lineNum = i + 1;
    const rawBody = match[1].replace(/-->\s*$/, '').replace(/\*\/\s*$/, '').trim();
    const colonIdx = rawBody.indexOf(':');
    if (colonIdx === -1) {
      invalidFindings.push({
        ruleId: 'meta-invalid-ignore',
        line: lineNum,
        severity: 'error',
        source: '.agents/hooks/lib/ignore.mjs',
        message: `Suppression directive missing mandatory ': <reason>' ("${rawBody}").`,
        fix: 'Add a justification after a colon: // agent-lint-ignore <rule-id>: <reason>',
      });
      continue;
    }
    const rulePart = rawBody.slice(0, colonIdx).trim();
    const reasonPart = rawBody.slice(colonIdx + 1).trim();
    if (!reasonPart) {
      invalidFindings.push({
        ruleId: 'meta-invalid-ignore',
        line: lineNum,
        severity: 'error',
        source: '.agents/hooks/lib/ignore.mjs',
        message: `Suppression directive for "${rulePart}" has an empty reason.`,
        fix: 'Provide a non-empty justification after the colon.',
      });
      continue;
    }

    const ruleIds = rulePart.split(/[,\s]+/).filter(Boolean);
    for (const rid of ruleIds) {
      if (validRuleIds && !validRuleIds.has(rid)) {
        invalidFindings.push({
          ruleId: 'meta-invalid-ignore',
          line: lineNum,
          severity: 'error',
          source: '.agents/hooks/lib/ignore.mjs',
          message: `Suppression references unknown rule-id "${rid}".`,
          fix: 'Use a valid rule-id from .agents/hooks/rule-catalog.json.',
        });
        continue;
      }
      // Applies to same line (inline comment) AND next line (previous-line comment)
      for (const targetLine of [lineNum, lineNum + 1]) {
        if (!suppressedByLine.has(targetLine)) suppressedByLine.set(targetLine, new Set());
        suppressedByLine.get(targetLine).add(rid);
      }
    }
  }

  return { suppressedByLine, invalidFindings };
}

export function isSuppressed(lineNumber, ruleId, parsedIgnores, designExceptions) {
  if (designExceptions && designExceptions.has(ruleId) && /^(ui|motion)-/.test(ruleId)) {
    return true;
  }
  const set = parsedIgnores?.suppressedByLine?.get(lineNumber);
  if (set && set.has(ruleId)) return true;
  // File-level suppression on line 1 applies to structural findings reported at line 1
  if (lineNumber === 1) {
    const first = parsedIgnores?.suppressedByLine?.get(1);
    if (first && first.has(ruleId)) return true;
  }
  return false;
}
