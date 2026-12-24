import { isTestFile, scanLines } from './helpers.mjs';

const SECRET_RE =
  /\b(?:AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|sk_live_[0-9A-Za-z]{16,}|rk_live_[0-9A-Za-z]{16,}|APP_USR-[0-9A-Za-z-]{20,}|EAA[0-9A-Za-z]{30,}|sk-(?:proj|svcacct|admin)-[0-9A-Za-z_-]{20,}|ghp_[0-9A-Za-z]{30,}|github_pat_[0-9A-Za-z_]{40,}|xox[baprs]-[0-9A-Za-z-]{10,}|sk-ant-[0-9A-Za-z_-]{20,})\b|-----BEGIN (?:RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----|(?:postgres|postgresql|mysql|mongodb(?:\+srv)?|redis|amqp):\/\/[^:/\s@]+:[^@\s]{3,}@/;
const PLACEHOLDER_RE = /your[_-]?(?:key|token|secret|password)|changeme|placeholder|example\.com|xxxx|\$\{|process\.env/i;

const SQL_INTERPOLATION_RE = /`\s*(?:SELECT|INSERT|UPDATE|DELETE)\b[^`]*\$\{[^}]+\}/i;
// Tags that send every ${value} as a bound parameter: Drizzle, postgres.js, Kysely, Slonik, Prisma.
const BINDING_SQL_TAG_RE = /(?<![\w$])(?:sql|\$queryRaw|\$executeRaw)(?:<[^`()]*>)?`[^`]*`?/g;
// Escape hatches that put raw text back into a tagged query.
const RAW_SQL_RE = /\b(?:raw|unsafe)\s*\(/;

export const rules = [
  {
    id: 'sec-no-hardcoded-secrets',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/key-hygiene/SKILL.md',
    check(ctx) {
      if (/\.(?:example|sample|template|md)$/i.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        SECRET_RE,
        {
          id: 'sec-no-hardcoded-secrets',
          severity: 'error',
          source: '.agents/skills/key-hygiene/SKILL.md',
          message: 'Hardcoded secret, API key, private key, or DB credential detected.',
          fix: 'Move the credential to an environment variable or secret vault and rotate if committed.',
        },
        { filter: (line) => !PLACEHOLDER_RE.test(line) },
      );
    },
  },
  {
    id: 'sec-no-public-env-secret',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/key-hygiene/SKILL.md',
    check(ctx) {
      return scanLines(
        ctx,
        /\b(?:NEXT_PUBLIC|VITE|REACT_APP|EXPO_PUBLIC|NUXT_PUBLIC)_[A-Z0-9_]*(?:SECRET|PRIVATE|PASSWORD|TOKEN|SERVICE_ROLE)[A-Z0-9_]*\b/,
        {
          id: 'sec-no-public-env-secret',
          severity: 'error',
          source: '.agents/skills/key-hygiene/SKILL.md',
          message: 'Secret or private token exposed via a client-public env prefix.',
          fix: 'Remove the public prefix and read the secret strictly on the server.',
        },
      );
    },
  },
  {
    id: 'sec-no-prod-sourcemaps',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/web-hardening/SKILL.md',
    check(ctx) {
      if (!/(?:next|vite|webpack|rollup|nuxt|astro)\.config\.|tsconfig\.json$/i.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /productionBrowserSourceMaps\s*:\s*true|sourcemap\s*:\s*(?:true|['"](?:inline|hidden)['"])|devtool\s*:\s*['"](?:source-map|eval-source-map)['"]/,
        {
          id: 'sec-no-prod-sourcemaps',
          severity: 'error',
          source: '.agents/skills/web-hardening/SKILL.md',
          message: 'Public production source maps enabled in build configuration.',
          fix: 'Disable public source maps in production (sourcemap: false) or upload privately to error tracking.',
        },
      );
    },
  },
  {
    id: 'sec-no-eval-or-function',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/input-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\beval\s*\(|\bnew\s+Function\s*\(/,
        {
          id: 'sec-no-eval-or-function',
          severity: 'error',
          source: '.agents/skills/input-hardening/SKILL.md',
          message: 'Dynamic code execution via eval() or new Function() detected.',
          fix: 'Replace with safe parsing (JSON.parse) or explicit dispatch tables.',
        },
      );
    },
  },
  {
    id: 'sec-no-unsafe-html',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/input-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|vue|svelte|astro|html)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\bdangerouslySetInnerHTML\b|\.innerHTML\s*=|\bdocument\.write\s*\(/,
        {
          id: 'sec-no-unsafe-html',
          severity: 'error',
          source: '.agents/skills/input-hardening/SKILL.md',
          message: 'Unsanitized HTML sink (dangerouslySetInnerHTML / innerHTML / document.write) detected.',
          fix: 'Render text safely via framework escaping or sanitize with a vetted HTML sanitizer.',
        },
      );
    },
  },
  {
    id: 'sec-no-sql-string-interpolation',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/input-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        SQL_INTERPOLATION_RE,
        {
          id: 'sec-no-sql-string-interpolation',
          severity: 'error',
          source: '.agents/skills/input-hardening/SKILL.md',
          message: 'SQL query constructed via template string interpolation (SQL injection risk).',
          fix: 'Use parameterized queries / prepared statements ($1, ?, or ORM bindings).',
        },
        { filter: (line) => RAW_SQL_RE.test(line) || SQL_INTERPOLATION_RE.test(line.replace(BINDING_SQL_TAG_RE, '')) },
      );
    },
  },
  {
    id: 'sec-no-cors-wildcard-credentials',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/web-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb|json|ya?ml)$/.test(ctx.relPath)) return [];
      if (!/origin\s*:\s*['"]\*['"]|Access-Control-Allow-Origin['"]?\s*[:=]\s*['"]\*['"]/i.test(ctx.content)) return [];
      if (!/credentials\s*:\s*true|Access-Control-Allow-Credentials['"]?\s*[:=]\s*['"]?true/i.test(ctx.content)) return [];
      return scanLines(
        ctx,
        /origin\s*:\s*['"]\*['"]|Access-Control-Allow-Origin['"]?\s*[:=]\s*['"]\*['"]/i,
        {
          id: 'sec-no-cors-wildcard-credentials',
          severity: 'error',
          source: '.agents/skills/web-hardening/SKILL.md',
          message: 'Wildcard CORS origin (*) combined with credentials: true.',
          fix: 'Use an explicit origin allowlist when credentials are enabled.',
        },
        { once: true },
      );
    },
  },
  {
    id: 'sec-no-insecure-cookie-flags',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/auth-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb)$/.test(ctx.relPath) || isTestFile(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /\b(?:httpOnly|httponly)\s*:\s*false\b|\bsecure\s*:\s*false\b/,
        {
          id: 'sec-no-insecure-cookie-flags',
          severity: 'error',
          source: '.agents/skills/auth-hardening/SKILL.md',
          message: 'Cookie explicitly disables httpOnly or secure flag.',
          fix: 'Set httpOnly: true, secure: true (in production), and sameSite: "lax" or "strict".',
        },
      );
    },
  },
  {
    id: 'sec-no-tls-verify-disabled',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/web-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb|sh|ya?ml)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /rejectUnauthorized\s*:\s*false|NODE_TLS_REJECT_UNAUTHORIZED\s*=\s*['"]?0['"]?|verify\s*=\s*False\b|InsecureSkipVerify\s*:\s*true/,
        {
          id: 'sec-no-tls-verify-disabled',
          severity: 'error',
          source: '.agents/skills/web-hardening/SKILL.md',
          message: 'TLS certificate verification is disabled (MITM vulnerability).',
          fix: 'Keep TLS verification enabled and configure trusted CA certificates if needed.',
        },
      );
    },
  },
  {
    id: 'sec-no-weak-password-hash',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/auth-hardening/SKILL.md',
    check(ctx) {
      if (!/\.(?:[cm]?[jt]sx?|py|php|go|rb)$/.test(ctx.relPath)) return [];
      return scanLines(
        ctx,
        /(?:createHash\(\s*['"](?:md5|sha1)['"]\s*\)|hashlib\.(?:md5|sha1)\(|\bmd5\s*\(|\bsha1\s*\()[^\r\n]*passw/i,
        {
          id: 'sec-no-weak-password-hash',
          severity: 'error',
          source: '.agents/skills/auth-hardening/SKILL.md',
          message: 'Weak hash algorithm (MD5/SHA-1) used on password data.',
          fix: 'Use Argon2id, scrypt, or bcrypt with per-user salts.',
        },
      );
    },
  },
  {
    id: 'sec-gitignore-env',
    domain: 'security',
    severity: 'error',
    source: '.agents/skills/key-hygiene/SKILL.md',
    check(ctx) {
      if (!/(?:^|\/)\.gitignore$/.test(ctx.relPath)) return [];
      if (/^\.env(?:\b|\*|\.)/m.test(ctx.content)) return [];
      return [
        {
          ruleId: 'sec-gitignore-env',
          line: 1,
          severity: 'error',
          source: '.agents/skills/key-hygiene/SKILL.md',
          message: '.gitignore does not exclude .env files.',
          fix: 'Add .env and .env.* (with !.env.example) to .gitignore.',
        },
      ];
    },
  },
];
