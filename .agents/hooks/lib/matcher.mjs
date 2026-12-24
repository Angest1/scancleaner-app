import path from 'node:path';

const regexCache = new Map();

export function normalizePath(inputPath, rootDir = '') {
  if (!inputPath || typeof inputPath !== 'string') return '';
  let normalized = inputPath.replace(/\\/g, '/').trim();
  if (rootDir) {
    const normRoot = path.resolve(rootDir).replace(/\\/g, '/');
    const resolved = path.isAbsolute(inputPath)
      ? path.resolve(inputPath).replace(/\\/g, '/')
      : path.resolve(rootDir, inputPath).replace(/\\/g, '/');
    const isWin = process.platform === 'win32';
    const rCmp = isWin ? resolved.toLowerCase() : resolved;
    const rootCmp = isWin ? normRoot.toLowerCase() : normRoot;
    if (rCmp === rootCmp) return '';
    if (rCmp.startsWith(rootCmp + '/')) {
      normalized = resolved.slice(normRoot.length + 1);
    } else if (path.isAbsolute(inputPath)) {
      normalized = resolved;
    }
  }
  return normalized.replace(/^\.\//, '').replace(/\/+/g, '/');
}

function expandBraces(pattern) {
  const match = pattern.match(/\{([^{}]+)\}/);
  if (!match) return [pattern];
  const parts = match[1].split(',');
  const results = [];
  for (const part of parts) {
    const next = pattern.slice(0, match.index) + part + pattern.slice(match.index + match[0].length);
    results.push(...expandBraces(next));
  }
  return results;
}

function globSegmentToRegex(glob) {
  let out = '^';
  let i = 0;
  while (i < glob.length) {
    const c = glob[i];
    if (c === '*') {
      if (glob[i + 1] === '*') {
        if (glob[i + 2] === '/') {
          out += '(?:.*/)?';
          i += 3;
        } else {
          out += '.*';
          i += 2;
        }
      } else {
        out += '[^/]*';
        i += 1;
      }
    } else if (c === '?') {
      out += '[^/]';
      i += 1;
    } else if ('\\.^$+()[]|{}'.includes(c)) {
      out += '\\' + c;
      i += 1;
    } else {
      out += c;
      i += 1;
    }
  }
  out += '$';
  return new RegExp(out, process.platform === 'win32' ? 'i' : '');
}

export function compileGlob(pattern) {
  const norm = pattern.replace(/\\/g, '/').replace(/^\.\//, '');
  if (regexCache.has(norm)) return regexCache.get(norm);
  const regexes = expandBraces(norm).map(globSegmentToRegex);
  regexCache.set(norm, regexes);
  return regexes;
}

export function matchesGlob(relPath, pattern) {
  const norm = normalizePath(relPath);
  if (!norm) return false;
  const regexes = compileGlob(pattern);
  return regexes.some((re) => re.test(norm));
}

export function matchesAny(relPath, patterns = []) {
  if (!Array.isArray(patterns) || patterns.length === 0) return false;
  const norm = normalizePath(relPath);
  if (!norm) return false;
  for (const pat of patterns) {
    if (matchesGlob(norm, pat)) return true;
  }
  return false;
}

export function isIgnored(relPath, manifest) {
  return matchesAny(relPath, manifest?.ignorePatterns || []);
}

export function resolveDomains(relPath, manifest) {
  const norm = normalizePath(relPath);
  if (!norm || isIgnored(norm, manifest)) return [];
  const matched = [];
  const domains = manifest?.domains || {};
  for (const [name, cfg] of Object.entries(domains)) {
    if (matchesAny(norm, cfg.ignorePatterns || [])) continue;
    if (matchesAny(norm, cfg.filePatterns || [])) {
      matched.push(name);
    }
  }
  return matched;
}

/** Narrower domain resolution for Read-Before-Write (uses `readGatePatterns` when defined, keeping static audit rules on full `filePatterns`). */
export function resolveReadDomains(relPath, manifest) {
  const norm = normalizePath(relPath);
  if (!norm || isIgnored(norm, manifest)) return [];
  const matched = [];
  const domains = manifest?.domains || {};
  for (const [name, cfg] of Object.entries(domains)) {
    if (matchesAny(norm, cfg.ignorePatterns || [])) continue;
    const patterns = Array.isArray(cfg.readGatePatterns) && cfg.readGatePatterns.length > 0 ? cfg.readGatePatterns : cfg.filePatterns || [];
    if (matchesAny(norm, patterns)) {
      matched.push(name);
    }
  }
  return matched;
}

export function collectDomainRequirements(domains, manifest) {
  const requiredReads = new Set();
  const ruleModules = new Set();
  const domainMap = manifest?.domains || {};
  for (const name of domains) {
    const cfg = domainMap[name];
    if (!cfg) continue;
    for (const r of cfg.requiredReads || []) requiredReads.add(normalizePath(r));
    for (const m of cfg.ruleModules || []) ruleModules.add(m);
  }
  return {
    requiredReads: [...requiredReads],
    ruleModules: [...ruleModules],
  };
}
