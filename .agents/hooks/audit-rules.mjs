#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { buildCoverageReport, formatCoverageTable } from './lib/coverage.mjs';
import {
  detectHarness,
  emitBlock,
  findProjectRoot,
  loadManifest,
  loadRuleCatalog,
  readStdinJson,
} from './lib/harness.mjs';
import { isSuppressed, loadDesignExceptions, parseIgnoreDirectives } from './lib/ignore.mjs';
import {
  collectDomainRequirements,
  isIgnored,
  normalizePath,
  resolveDomains,
} from './lib/matcher.mjs';
import { errorsToReportOnStop, isStopEvent } from './lib/stop-gate.mjs';
import { getAllStaticRuleIds, getRulesByModules } from './rules/index.mjs';

function parseArgs(argv) {
  const opts = {
    mode: 'changed',
    files: [],
    domains: [],
    strict: false,
    coverage: false,
    checkSkills: false,
    json: false,
    hook: false,
    cwd: process.cwd(),
  };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--staged') opts.mode = 'staged';
    else if (a === '--changed') opts.mode = 'changed';
    else if (a === '--all') opts.mode = 'all';
    else if (a === '--strict') opts.strict = true;
    else if (a === '--coverage') opts.coverage = true;
    else if (a === '--check-skills') opts.checkSkills = true;
    else if (a === '--json') opts.json = true;
    else if (a === '--hook') opts.hook = true;
    else if (a === '--cwd' && argv[i + 1]) opts.cwd = argv[++i];
    else if (a === '--domain' && argv[i + 1]) {
      opts.domains.push(...argv[++i].split(',').map((d) => d.trim()).filter(Boolean));
    } else if (a === '--files') {
      opts.mode = 'files';
      while (argv[i + 1] && !argv[i + 1].startsWith('--')) {
        opts.files.push(argv[++i]);
      }
    }
  }
  return opts;
}

function listGitFiles(projectRoot, args) {
  try {
    const out = execFileSync('git', args, { cwd: projectRoot, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
    return out
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
  } catch {
    return [];
  }
}

function walkAllFiles(projectRoot, manifest, dir = projectRoot, acc = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const abs = path.join(dir, entry.name);
    const rel = normalizePath(abs, projectRoot);
    if (!rel || isIgnored(rel, manifest)) continue;
    if (entry.isDirectory()) {
      if (isIgnored(`${rel}/`, manifest)) continue;
      walkAllFiles(projectRoot, manifest, abs, acc);
    } else if (entry.isFile()) {
      acc.push(rel);
    }
  }
  return acc;
}

function resolveTargetFiles(projectRoot, manifest, opts) {
  if (opts.mode === 'files') {
    return opts.files.map((f) => normalizePath(f, projectRoot)).filter(Boolean);
  }
  if (opts.mode === 'staged') {
    return listGitFiles(projectRoot, ['diff', '--cached', '--name-only', '--diff-filter=ACMR']);
  }
  if (opts.mode === 'changed') {
    const tracked = listGitFiles(projectRoot, ['diff', '--name-only', '--diff-filter=ACMR', 'HEAD']);
    const staged = listGitFiles(projectRoot, ['diff', '--cached', '--name-only', '--diff-filter=ACMR']);
    const untracked = listGitFiles(projectRoot, ['ls-files', '--others', '--exclude-standard']);
    return [...new Set([...tracked, ...staged, ...untracked])];
  }
  return walkAllFiles(projectRoot, manifest);
}

export function auditFile({ projectRoot, relPath, content, manifest, catalogIds, designExceptions, domainFilter = [] }) {
  const norm = normalizePath(relPath, projectRoot);
  if (!norm || isIgnored(norm, manifest)) return { findings: [], domains: [] };
  let domains = resolveDomains(norm, manifest);
  if (domainFilter.length > 0) {
    domains = domains.filter((d) => domainFilter.includes(d));
  }
  if (domains.length === 0) return { findings: [], domains: [] };

  const { ruleModules } = collectDomainRequirements(domains, manifest);
  const rules = getRulesByModules(ruleModules);
  const lfContent = String(content).replace(/\r\n/g, '\n');
  const lines = lfContent.split('\n');
  const parsedIgnores = parseIgnoreDirectives(lfContent, catalogIds);
  const findings = [...parsedIgnores.invalidFindings.map((f) => ({ ...f, file: norm, domain: 'meta' }))];

  const ctx = { projectRoot, relPath: norm, content: lfContent, lines };
  for (const rule of rules) {
    const hits = rule.check(ctx) || [];
    for (const hit of hits) {
      if (isSuppressed(hit.line, hit.ruleId, parsedIgnores, designExceptions)) continue;
      findings.push({ ...hit, file: norm, domain: rule.domain });
    }
  }
  return { findings, domains };
}

export function runAudit(projectRoot, opts) {
  const manifest = loadManifest(projectRoot);
  const catalog = loadRuleCatalog(projectRoot);
  const catalogIds = new Set([...(catalog.rules || []).map((r) => r.id), ...getAllStaticRuleIds()]);
  const designExceptions = loadDesignExceptions(projectRoot);
  const files = resolveTargetFiles(projectRoot, manifest, opts);

  const allFindings = [];
  const touchedDomains = new Set();
  for (const rel of files) {
    const abs = path.join(projectRoot, rel);
    if (!fs.existsSync(abs) || !fs.statSync(abs).isFile()) continue;
    let content;
    try {
      content = fs.readFileSync(abs, 'utf8');
    } catch {
      continue;
    }
    const { findings, domains } = auditFile({
      projectRoot,
      relPath: rel,
      content,
      manifest,
      catalogIds,
      designExceptions,
      domainFilter: opts.domains,
    });
    for (const d of domains) touchedDomains.add(d);
    allFindings.push(...findings);
  }

  let errors = 0;
  let warns = 0;
  const byDomain = {};
  for (const f of allFindings) {
    const effSev = opts.strict && f.severity === 'warn' ? 'error' : f.severity;
    f.effectiveSeverity = effSev;
    if (effSev === 'error') errors += 1;
    else warns += 1;
    byDomain[f.domain] = (byDomain[f.domain] || 0) + 1;
  }

  return {
    filesScanned: files.length,
    findings: allFindings,
    errors,
    warns,
    byDomain,
    touchedDomains: [...touchedDomains],
  };
}

export function auditDomainCraftSkills(projectRoot) {
  const specs = [
    { name: 'reframe-game', lexicon: 'game-craft-lexicon.md', maxChars: 3200 },
    { name: 'reframe-app', lexicon: 'app-craft-lexicon.md', maxChars: 3200 },
    { name: 'video-prod', lexicon: 'video-craft-lexicon.md', maxChars: 3200 },
  ];
  const problems = [];
  for (const spec of specs) {
    const dir = path.join(projectRoot, '.agents', 'skills', spec.name);
    if (!fs.existsSync(dir)) continue;
    const skillPath = path.join(dir, 'SKILL.md');
    const lexPath = path.join(dir, 'references', spec.lexicon);
    if (!fs.existsSync(skillPath)) {
      problems.push(`${spec.name}: missing SKILL.md`);
      continue;
    }
    const skill = fs.readFileSync(skillPath, 'utf8').replace(/\r\n/g, '\n');
    if (!new RegExp(`^---\\nname: ${spec.name}\\ndescription: .{40,}`, 'm').test(skill)) {
      problems.push(`${spec.name}: invalid or incomplete frontmatter`);
    }
    const size = [...skill].length;
    if (size > spec.maxChars) problems.push(`${spec.name}: SKILL.md has ${size} chars (limit ${spec.maxChars})`);
    if (!fs.existsSync(lexPath)) {
      problems.push(`${spec.name}: missing references/${spec.lexicon}`);
    } else {
      const lex = fs.readFileSync(lexPath, 'utf8').replace(/\r\n/g, '\n');
      const anchors = new Set([...lex.matchAll(/^## .*\{#([\w-]+)\}/gm)].map((m) => m[1]));
      for (const [, cited] of skill.matchAll(/`#([a-z][\w-]*)`/g)) {
        if (!anchors.has(cited)) problems.push(`${spec.name}: SKILL.md cites missing anchor #${cited}`);
      }
    }
    const tplDir = path.join(dir, 'templates');
    if (fs.existsSync(tplDir)) {
      for (const f of fs.readdirSync(tplDir).filter((n) => n.endsWith('.json'))) {
        try {
          JSON.parse(fs.readFileSync(path.join(tplDir, f), 'utf8'));
        } catch (err) {
          problems.push(`${spec.name}: invalid JSON in templates/${f}: ${err.message}`);
        }
      }
    }
  }
  return problems;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  const payload = opts.hook ? readStdinJson() : {};
  const projectRoot = findProjectRoot(payload.cwd || payload.workspace_roots?.[0] || payload.workspacePaths?.[0] || opts.cwd);
  const manifest = loadManifest(projectRoot);
  const catalog = loadRuleCatalog(projectRoot);

  if (opts.checkSkills) {
    const problems = auditDomainCraftSkills(projectRoot);
    if (opts.json) process.stdout.write(JSON.stringify({ ok: problems.length === 0, problems }, null, 2) + '\n');
    else process.stdout.write(problems.length === 0 ? 'Domain craft skills audit: OK\n' : `Domain craft skills audit FAILED:\n- ${problems.join('\n- ')}\n`);
    process.exit(problems.length > 0 ? 1 : 0);
  }

  if (opts.coverage) {
    const report = buildCoverageReport(catalog, manifest);
    if (opts.json) process.stdout.write(JSON.stringify(report, null, 2) + '\n');
    else process.stdout.write(formatCoverageTable(report) + '\n');
    process.exit(report.totals.missingStatic.length > 0 ? 1 : 0);
  }

  const res = runAudit(projectRoot, opts);
  if (opts.json) {
    process.stdout.write(JSON.stringify(res, null, 2) + '\n');
    process.exit(res.errors > 0 ? 1 : 0);
  }

  const isStop = opts.hook && isStopEvent(payload);
  let findings = res.findings;
  if (isStop) {
    const errors = findings.filter((f) => f.effectiveSeverity === 'error');
    const fresh = errorsToReportOnStop(projectRoot, payload, errors);
    if (fresh.length === 0) {
      // systemMessage reaches the user only: it does not cost the model another turn
      if (errors.length > 0) {
        const systemMessage = `audit-rules: ${errors.length} error(s) still open in uncommitted files. The pre-commit hook will block them. Details: node .agents/hooks/audit-rules.mjs --changed`;
        process.stdout.write(JSON.stringify({ systemMessage }) + '\n');
      }
      process.exit(0);
    }
    findings = findings.filter((f) => f.effectiveSeverity !== 'error' || fresh.includes(f));
  }

  const lines = findings.map(
    (f) => `${f.file}:${f.line} [${f.ruleId}] (${f.effectiveSeverity}) [${f.source}]: ${f.message} -> Fix: ${f.fix}`,
  );
  const domainSummary = Object.entries(res.byDomain)
    .map(([d, c]) => `${d}=${c}`)
    .join(', ');
  lines.push(
    `Audit summary: files=${res.filesScanned} errors=${res.errors} warnings=${res.warns}${domainSummary ? ` | domains: ${domainSummary}` : ''}`,
  );

  if (isStop) {
    lines.push(
      'Reported once per session. Fix the errors your changes caused. For a false positive in your own code add "agent-lint-ignore <rule-id>: <reason>". Leave errors that were there before you: mention them to the user in one line and end the turn.',
    );
  }

  if (opts.hook && res.errors > 0) {
    emitBlock(detectHarness(payload), lines.join('\n'));
  }
  process.stdout.write(lines.join('\n') + '\n');
  if (res.errors > 0) process.exit(1);
}

if (process.argv[1]?.endsWith('audit-rules.mjs')) {
  main();
}
