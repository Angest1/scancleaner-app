import fs from 'node:fs';
import path from 'node:path';

const PUBLIC_DOMAINS = new Set([
  'github.com',
  'raw.githubusercontent.com',
  'w3.org',
  'developer.mozilla.org',
  'example.com',
  'example.org',
  'example.net',
  'localhost',
  'npmjs.org',
  'npmjs.com',
  'nodejs.org',
  'ietf.org',
  'owasp.org',
  'schema.org',
  'googleapis.com',
  'google.com',
  'anthropic.com',
  'openai.com',
  'cursor.com',
  'claude.ai',
  'semver.org',
  'spdx.org',
  'creativecommons.org',
  'mit-license.org',
]);

const GENERIC_PROJECT_NAMES = new Set([
  'app',
  'web',
  'api',
  'src',
  'main',
  'root',
  'test',
  'demo',
  'repo',
  'site',
  'docs',
  'core',
  'client',
  'server',
  'backend',
  'frontend',
  'project',
]);

const SECRET_PATTERNS = [
  { reason: 'Potential OpenAI/Stripe secret key (sk-...)', regex: /\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{16,}\b/ },
  { reason: 'Potential GitHub token (ghp_/gho_/github_pat_)', regex: /\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b|\bgithub_pat_[A-Za-z0-9_]{20,}\b/ },
  { reason: 'Potential Google API key (AIza...)', regex: /\bAIza[0-9A-Za-z_-]{20,}\b/ },
  { reason: 'Potential database connection string with credentials', regex: /\b(?:postgres|postgresql|mysql|mongodb(?:\+srv)?|redis):\/\/[^\s"'`]+:[^\s"'`]+@[^\s"'`]+/i },
  { reason: 'Potential JWT token (eyJ...)', regex: /\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b/ },
  { reason: 'Potential AWS access key (AKIA...)', regex: /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/ },
  { reason: 'Potential Stripe/Supabase secret key', regex: /\b(?:rk_live_|sk_live_|whsec_|sbp_|sb_secret_)[A-Za-z0-9_-]{16,}\b/ },
];

const ABS_PATH_PATTERNS = [
  { reason: 'Absolute Windows user path', regex: /[A-Za-z]:\\Users\\[^\s"'`<>|]+/i },
  { reason: 'Absolute WSL UNC path', regex: /\\\\wsl(?:\.localhost|\$)\\[^\s"'`<>|]+/i },
  { reason: 'Absolute macOS user path', regex: /(?:^|[\s"'`(])\/Users\/[A-Za-z0-9._-]+(?:\/[^\s"'`)]*)?/ },
  { reason: 'Absolute Linux home path', regex: /(?:^|[\s"'`(])\/home\/[A-Za-z0-9._-]+(?:\/[^\s"'`)]*)?/ },
];

function escapeRegex(str) {
  return str.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function isPublicDomain(domain) {
  const lower = domain.toLowerCase().replace(/^www\./, '');
  if (PUBLIC_DOMAINS.has(lower)) return true;
  for (const pub of PUBLIC_DOMAINS) {
    if (lower.endsWith(`.${pub}`)) return true;
  }
  return false;
}

export function collectProjectSignals(projectDir) {
  const names = new Set();
  const folderName = path.basename(path.resolve(projectDir));
  if (folderName.length >= 4 && !GENERIC_PROJECT_NAMES.has(folderName.toLowerCase())) {
    names.add(folderName);
  }

  const domains = new Set();
  const emails = new Set();

  const extractFromText = (text) => {
    for (const m of text.matchAll(/\b[A-Za-z0-9._%+-]+@([A-Za-z0-9.-]+\.[A-Za-z]{2,})\b/g)) {
      if (!isPublicDomain(m[1])) {
        emails.add(m[0].toLowerCase());
        domains.add(m[1].toLowerCase());
      }
    }
    for (const m of text.matchAll(/https?:\/\/([A-Za-z0-9.-]+\.[A-Za-z]{2,})/gi)) {
      const d = m[1].toLowerCase().replace(/^www\./, '');
      if (!isPublicDomain(d)) domains.add(d);
    }
  };

  const pkgPath = path.join(projectDir, 'package.json');
  if (fs.existsSync(pkgPath)) {
    try {
      const raw = fs.readFileSync(pkgPath, 'utf8');
      const pkg = JSON.parse(raw);
      if (typeof pkg.name === 'string') {
        const clean = pkg.name.replace(/^@[^/]+\//, '').trim();
        if (clean.length >= 4 && !GENERIC_PROJECT_NAMES.has(clean.toLowerCase())) {
          names.add(clean);
        }
        if (pkg.name.length >= 4 && pkg.name !== clean) names.add(pkg.name);
      }
      extractFromText(raw);
    } catch {
      // Ignore malformed package.json
    }
  }

  const envExample = path.join(projectDir, '.env.example');
  if (fs.existsSync(envExample)) {
    try {
      extractFromText(fs.readFileSync(envExample, 'utf8'));
    } catch {
      // Ignore unreadable .env.example
    }
  }

  return {
    names: [...names],
    domains: [...domains],
    emails: [...emails],
  };
}

export function scanFileForLeaks(absPath, displayPath, signals) {
  const findings = [];
  if (!fs.existsSync(absPath)) return findings;
  const buf = fs.readFileSync(absPath);
  const limit = Math.min(buf.length, 8192);
  for (let i = 0; i < limit; i += 1) {
    if (buf[i] === 0) return findings; // Skip binary files
  }

  const lines = buf.toString('utf8').split(/\r?\n/);
  const nameRegexes = signals.names.map((n) => ({
    name: n,
    regex: new RegExp(`(?<![A-Za-z0-9_])${escapeRegex(n)}(?![A-Za-z0-9_])`, 'i'),
  }));
  const domainRegexes = signals.domains.map((d) => ({
    domain: d,
    regex: new RegExp(`(?<![A-Za-z0-9.-])${escapeRegex(d)}(?![A-Za-z0-9.-])`, 'i'),
  }));
  const emailRegexes = signals.emails.map((e) => ({
    email: e,
    regex: new RegExp(escapeRegex(e), 'i'),
  }));

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    const lineNo = i + 1;

    for (const pat of ABS_PATH_PATTERNS) {
      const m = line.match(pat.regex);
      if (m) findings.push({ file: displayPath, line: lineNo, reason: pat.reason, snippet: m[0] });
    }
    for (const pat of SECRET_PATTERNS) {
      const m = line.match(pat.regex);
      if (m) findings.push({ file: displayPath, line: lineNo, reason: pat.reason, snippet: m[0].slice(0, 24) + '...' });
    }
    for (const nr of nameRegexes) {
      if (nr.regex.test(line)) {
        findings.push({ file: displayPath, line: lineNo, reason: `Project-specific name detected ("${nr.name}")`, snippet: nr.name });
      }
    }
    for (const er of emailRegexes) {
      if (er.regex.test(line)) {
        findings.push({ file: displayPath, line: lineNo, reason: `Project-specific email detected ("${er.email}")`, snippet: er.email });
      }
    }
    for (const dr of domainRegexes) {
      if (dr.regex.test(line)) {
        findings.push({ file: displayPath, line: lineNo, reason: `Project-specific domain detected ("${dr.domain}")`, snippet: dr.domain });
      }
    }
  }
  return findings;
}

export function scanCandidatesForLeaks(projectDir, candidates) {
  const signals = collectProjectSignals(projectDir);
  const all = [];
  for (const item of candidates) {
    all.push(...scanFileForLeaks(item.srcAbs, item.displayPath || item.targetRel, signals));
  }
  return all;
}
