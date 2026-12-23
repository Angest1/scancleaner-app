import fs from 'node:fs';
import path from 'node:path';

const SOURCE = '.agents/skills/memory-protocol/SKILL.md';
const ALLOWED_TYPES = new Set(['architecture', 'gotcha', 'decision', 'feedback']);
const KEBAB_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

export const MEMORY_SECRET_RE =
  /\b(?:AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|sk_live_[0-9A-Za-z]{16,}|rk_live_[0-9A-Za-z]{16,}|APP_USR-[0-9A-Za-z-]{20,}|EAA[0-9A-Za-z]{30,}|sk-(?:proj|svcacct|admin)-[0-9A-Za-z_-]{16,}|sk-ant-[0-9A-Za-z_-]{16,}|sk-[0-9A-Za-z]{20,}|ghp_[0-9A-Za-z]{20,}|github_pat_[0-9A-Za-z_]{20,}|xox[baprs]-[0-9A-Za-z-]{10,}|eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})\b|-----BEGIN (?:RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----|(?:postgres|postgresql|mysql|mongodb(?:\+srv)?|redis|amqp):\/\/[^:/\s@]+:[^@\s]{3,}@|\b(?:password|passwd|api_key|apikey|secret_key|client_secret|access_token)\s*[:=]\s*['"]?[A-Za-z0-9_!@#$%^&*.-]{8,}['"]?/i;

export const PLACEHOLDER_RE =
  /your[_-]?(?:key|token|secret|password)|changeme|placeholder|example\.com|xxxx|\$\{|process\.env|<[a-z0-9_-]+>/i;

function isMemoryIndex(relPath) {
  return relPath === '.agents/memory/MEMORY.md';
}

function isMemoryTopic(relPath) {
  return /^\.agents\/memory\/topics\/[^/]+\.md$/i.test(relPath);
}

function isMemoryFile(relPath) {
  return relPath.startsWith('.agents/memory/') && relPath.endsWith('.md');
}

function isLocalMemoryFile(relPath) {
  return relPath === '.agents/local/HANDOFF.md' || relPath === '.agents/local/MEMORY.local.md';
}

function parseTopicFrontmatter(lines) {
  if (!lines.length || lines[0].trim() !== '---') {
    return { valid: false, error: 'Missing opening YAML frontmatter delimiter (---) on line 1.', line: 1 };
  }
  let endIdx = -1;
  for (let i = 1; i < lines.length; i += 1) {
    if (lines[i].trim() === '---') {
      endIdx = i;
      break;
    }
  }
  if (endIdx < 0) {
    return { valid: false, error: 'Missing closing YAML frontmatter delimiter (---).', line: 1 };
  }

  const fields = {};
  const anchors = [];
  const anchorLines = [];
  let inAnchors = false;
  let anchorsDeclared = false;

  for (let i = 1; i < endIdx; i += 1) {
    const raw = lines[i];
    const trimmed = raw.trim();
    if (!trimmed || trimmed.startsWith('#')) continue;

    if (inAnchors && /^\s*-\s+/.test(raw)) {
      const val = raw.replace(/^\s*-\s+/, '').trim().replace(/^['"]|['"]$/g, '');
      if (val) {
        anchors.push(val);
        anchorLines.push(i + 1);
      }
      continue;
    }

    inAnchors = false;
    const kv = raw.match(/^([a-z_]+)\s*:\s*(.*)$/);
    if (!kv) continue;
    const key = kv[1];
    const val = kv[2].trim();

    if (key === 'anchors') {
      anchorsDeclared = true;
      if (val === '[]') {
        inAnchors = false;
      } else if (val.startsWith('[') && val.endsWith(']')) {
        const inner = val.slice(1, -1).trim();
        if (inner) {
          for (const part of inner.split(',')) {
            const item = part.trim().replace(/^['"]|['"]$/g, '');
            if (item) {
              anchors.push(item);
              anchorLines.push(i + 1);
            }
          }
        }
      } else if (!val) {
        inAnchors = true;
      } else {
        anchorsDeclared = false;
      }
      continue;
    }
    fields[key] = { value: val.replace(/^['"]|['"]$/g, ''), line: i + 1 };
  }

  return { valid: true, fields, anchors, anchorLines, anchorsDeclared, endLine: endIdx + 1 };
}

function extractTopicLinks(lines) {
  const links = [];
  const re = /\]\(\s*(?:\.\/)?(topics\/[^)\s#]+\.md)(?:#[^)]*)?\s*\)/g;
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim().startsWith('<!--')) continue;
    re.lastIndex = 0;
    let m;
    while ((m = re.exec(line)) !== null) {
      links.push({ relTopic: m[1], line: i + 1 });
    }
  }
  return links;
}

export const rules = [
  {
    id: 'memory-index-line-limit',
    domain: 'memory',
    severity: 'error',
    source: SOURCE,
    check(ctx) {
      if (!isMemoryIndex(ctx.relPath)) return [];
      const count = ctx.lines.length;
      if (count > 180) {
        return [{
          ruleId: 'memory-index-line-limit',
          line: 181,
          severity: 'error',
          source: SOURCE,
          message: `MEMORY.md has ${count} lines (hard limit: 180). Oversized index causes context rot.`,
          fix: 'Prune stale entries and keep only 1-line links to topics/*.md (target <= 150 lines).',
        }];
      }
      if (count > 150) {
        return [{
          ruleId: 'memory-index-line-limit',
          line: 151,
          severity: 'warn',
          source: SOURCE,
          message: `MEMORY.md has ${count} lines (recommended limit: 150).`,
          fix: 'Trim MEMORY.md to <= 150 lines by consolidating topics under .agents/memory/topics/.',
        }];
      }
      return [];
    },
  },
  {
    id: 'memory-index-broken-links',
    domain: 'memory',
    severity: 'error',
    source: SOURCE,
    check(ctx) {
      if (!isMemoryIndex(ctx.relPath)) return [];
      const findings = [];
      for (const link of extractTopicLinks(ctx.lines)) {
        const abs = path.join(ctx.projectRoot, '.agents', 'memory', link.relTopic);
        if (!fs.existsSync(abs)) {
          findings.push({
            ruleId: 'memory-index-broken-links',
            line: link.line,
            severity: 'error',
            source: SOURCE,
            message: `Broken topic link in MEMORY.md: "${link.relTopic}" does not exist on disk.`,
            fix: `Create ".agents/memory/${link.relTopic}" or remove the stale link from MEMORY.md.`,
          });
        }
      }
      return findings;
    },
  },
  {
    id: 'memory-orphan-topics',
    domain: 'memory',
    severity: 'warn',
    source: SOURCE,
    check(ctx) {
      const findings = [];
      if (isMemoryIndex(ctx.relPath)) {
        const topicsDir = path.join(ctx.projectRoot, '.agents', 'memory', 'topics');
        if (!fs.existsSync(topicsDir)) return [];
        const linked = new Set(extractTopicLinks(ctx.lines).map((l) => l.relTopic));
        for (const entry of fs.readdirSync(topicsDir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
          if (!entry.isFile() || !entry.name.endsWith('.md')) continue;
          const relTopic = `topics/${entry.name}`;
          if (!linked.has(relTopic)) {
            findings.push({
              ruleId: 'memory-orphan-topics',
              line: 1,
              severity: 'warn',
              source: SOURCE,
              message: `Orphan memory topic ".agents/memory/${relTopic}" is not indexed in MEMORY.md.`,
              fix: `Add a 1-line link to (${relTopic}) in .agents/memory/MEMORY.md or delete the unused topic.`,
            });
          }
        }
        return findings;
      }
      if (isMemoryTopic(ctx.relPath)) {
        const indexPath = path.join(ctx.projectRoot, '.agents', 'memory', 'MEMORY.md');
        if (!fs.existsSync(indexPath)) return [];
        const indexLines = fs.readFileSync(indexPath, 'utf8').replace(/\r\n/g, '\n').split('\n');
        const linked = new Set(extractTopicLinks(indexLines).map((l) => l.relTopic));
        const relTopic = `topics/${path.basename(ctx.relPath)}`;
        if (!linked.has(relTopic)) {
          findings.push({
            ruleId: 'memory-orphan-topics',
            line: 1,
            severity: 'warn',
            source: SOURCE,
            message: `Topic "${relTopic}" is not linked from .agents/memory/MEMORY.md.`,
            fix: `Add a 1-line link to (${relTopic}) in .agents/memory/MEMORY.md.`,
          });
        }
      }
      return findings;
    },
  },
  {
    id: 'memory-topic-frontmatter',
    domain: 'memory',
    severity: 'error',
    source: SOURCE,
    check(ctx) {
      if (!isMemoryTopic(ctx.relPath)) return [];
      const fm = parseTopicFrontmatter(ctx.lines);
      if (!fm.valid) {
        return [{
          ruleId: 'memory-topic-frontmatter',
          line: fm.line,
          severity: 'error',
          source: SOURCE,
          message: fm.error,
          fix: 'Add YAML frontmatter with id, type, description, last_verified (YYYY-MM-DD), and anchors array.',
        }];
      }
      const issues = [];
      const id = fm.fields.id?.value || '';
      const type = fm.fields.type?.value || '';
      const desc = fm.fields.description?.value || '';
      const verified = fm.fields.last_verified?.value || '';
      if (!id || !KEBAB_RE.test(id)) issues.push('id (kebab-case)');
      if (!ALLOWED_TYPES.has(type)) issues.push('type (architecture|gotcha|decision|feedback)');
      if (!desc) issues.push('description');
      if (!DATE_RE.test(verified)) issues.push('last_verified (YYYY-MM-DD)');
      if (!fm.anchorsDeclared) issues.push('anchors (YAML array)');
      if (issues.length === 0) return [];
      return [{
        ruleId: 'memory-topic-frontmatter',
        line: 1,
        severity: 'error',
        source: SOURCE,
        message: `Invalid or missing topic frontmatter field(s): ${issues.join(', ')}.`,
        fix: 'Follow .agents/skills/memory-protocol/templates/topic-template.md.',
      }];
    },
  },
  {
    id: 'memory-no-secrets',
    domain: 'memory',
    severity: 'error',
    source: SOURCE,
    check(ctx) {
      if (!isMemoryFile(ctx.relPath) && !isLocalMemoryFile(ctx.relPath)) return [];
      const findings = [];
      for (let i = 0; i < ctx.lines.length; i += 1) {
        const line = ctx.lines[i];
        if (PLACEHOLDER_RE.test(line)) continue;
        if (MEMORY_SECRET_RE.test(line)) {
          findings.push({
            ruleId: 'memory-no-secrets',
            line: i + 1,
            severity: 'error',
            source: SOURCE,
            message: 'Credential, API key, JWT, private key, or secret detected in agent memory.',
            fix: 'Remove the secret immediately, reference the env var name only, and rotate if committed.',
          });
        }
      }
      return findings;
    },
  },
  {
    id: 'memory-no-code-dump',
    domain: 'memory',
    severity: 'warn',
    source: SOURCE,
    check(ctx) {
      if (!isMemoryFile(ctx.relPath)) return [];
      const findings = [];
      let fenceStart = -1;
      for (let i = 0; i < ctx.lines.length; i += 1) {
        const trimmed = ctx.lines[i].trim();
        if (trimmed.startsWith('```')) {
          if (fenceStart < 0) {
            fenceStart = i;
          } else {
            const blockLines = i - fenceStart - 1;
            if (blockLines > 25) {
              findings.push({
                ruleId: 'memory-no-code-dump',
                line: fenceStart + 1,
                severity: 'warn',
                source: SOURCE,
                message: `Fenced code block has ${blockLines} lines (limit: 25). Avoid duplicating source code in memory.`,
                fix: 'Reference file paths in frontmatter anchors instead of pasting large code blocks.',
              });
            }
            fenceStart = -1;
          }
        }
      }
      return findings;
    },
  },
  {
    id: 'memory-stale-anchor',
    domain: 'memory',
    severity: 'warn',
    source: SOURCE,
    check(ctx) {
      if (!isMemoryTopic(ctx.relPath)) return [];
      const fm = parseTopicFrontmatter(ctx.lines);
      if (!fm.valid || !fm.anchors.length) return [];
      const findings = [];
      for (let i = 0; i < fm.anchors.length; i += 1) {
        const anchor = fm.anchors[i];
        const abs = path.join(ctx.projectRoot, anchor);
        if (!fs.existsSync(abs)) {
          findings.push({
            ruleId: 'memory-stale-anchor',
            line: fm.anchorLines[i] || 1,
            severity: 'warn',
            source: SOURCE,
            message: `Stale anchor "${anchor}" does not exist in the repository.`,
            fix: 'Verify if the file was renamed or deleted; update anchors or prune this memory topic.',
          });
        }
      }
      return findings;
    },
  },
];
