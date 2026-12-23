import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

export function execGit(dir, args, opts = {}) {
  return execFileSync('git', args, {
    cwd: dir,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    ...opts,
  }).trim();
}

export function isGitRepo(dir) {
  try {
    return execGit(dir, ['rev-parse', '--is-inside-work-tree']) === 'true';
  } catch {
    return false;
  }
}

export function getHeadCommit(dir) {
  try {
    const sha = execGit(dir, ['rev-parse', 'HEAD']);
    if (!/^[0-9a-f]{40}$/i.test(sha)) return null;
    return { sha, shortSha: sha.slice(0, 7) };
  } catch {
    return null;
  }
}

export function getRemoteUrl(dir, remoteName = 'origin') {
  try {
    return execGit(dir, ['remote', 'get-url', remoteName]) || '';
  } catch {
    return '';
  }
}

export function isWorktreeClean(dir) {
  try {
    const status = execGit(dir, ['status', '--porcelain']);
    return status.length === 0;
  } catch {
    return false;
  }
}

export function getCurrentBranch(dir) {
  try {
    return execGit(dir, ['rev-parse', '--abbrev-ref', 'HEAD']);
  } catch {
    return '';
  }
}

export function branchExists(dir, branchName) {
  try {
    execGit(dir, ['rev-parse', '--verify', `refs/heads/${branchName}`]);
    return true;
  } catch {
    return false;
  }
}

export function createBranch(dir, branchName) {
  execGit(dir, ['checkout', '-b', branchName]);
}

export function checkoutBranch(dir, branchName) {
  execGit(dir, ['checkout', branchName]);
}

export function stageAndCommit(dir, relPaths, message) {
  if (!Array.isArray(relPaths) || relPaths.length === 0) {
    throw new Error('No files provided to stage and commit.');
  }
  const normalized = relPaths.map((p) => p.replace(/\\/g, '/'));
  execGit(dir, ['add', '--', ...normalized]);
  execGit(dir, ['commit', '-m', message]);
  return getHeadCommit(dir);
}

export function pushBranch(dir, branchName, remoteName = 'origin') {
  execGit(dir, ['push', '-u', remoteName, branchName]);
}

export function createPullRequest(dir, title, body) {
  try {
    const args = ['pr', 'create', '--fill'];
    if (title) args.push('--title', title);
    if (body) args.push('--body', body);
    const out = execFileSync('gh', args, {
      cwd: dir,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
    }).trim();
    return { ok: true, url: out };
  } catch (err) {
    const msg = err?.code === 'ENOENT'
      ? 'GitHub CLI (gh) is not installed. Open a PR manually from the pushed branch.'
      : (err?.stderr?.toString().trim() || err?.message || 'gh pr create failed');
    return { ok: false, error: msg };
  }
}

/**
 * Zero-subprocess Git HEAD resolver for ultra-fast passive checks (< 25ms).
 * Supports standard .git directories, gitdir files (worktrees), loose refs, and packed-refs.
 */
export function readGitHeadFast(repoDir) {
  try {
    const dotGit = path.join(repoDir, '.git');
    if (!fs.existsSync(dotGit)) return null;
    let gitDir = dotGit;
    if (fs.statSync(dotGit).isFile()) {
      const ptr = fs.readFileSync(dotGit, 'utf8').trim();
      const m = ptr.match(/^gitdir:\s*(.+)$/i);
      if (!m) return null;
      gitDir = path.resolve(repoDir, m[1].trim());
    }
    const headFile = path.join(gitDir, 'HEAD');
    if (!fs.existsSync(headFile)) return null;
    const headRaw = fs.readFileSync(headFile, 'utf8').trim();
    if (/^[0-9a-f]{40}$/i.test(headRaw)) return headRaw;
    const refMatch = headRaw.match(/^ref:\s*(.+)$/);
    if (!refMatch) return null;
    const refName = refMatch[1].trim();
    const looseRef = path.join(gitDir, ...refName.split('/'));
    if (fs.existsSync(looseRef)) {
      const sha = fs.readFileSync(looseRef, 'utf8').trim();
      if (/^[0-9a-f]{40}$/i.test(sha)) return sha;
    }
    const packedFile = path.join(gitDir, 'packed-refs');
    if (fs.existsSync(packedFile)) {
      const lines = fs.readFileSync(packedFile, 'utf8').split(/\r?\n/);
      for (const line of lines) {
        if (!line || line.startsWith('#') || line.startsWith('^')) continue;
        const [sha, ref] = line.trim().split(/\s+/);
        if (ref === refName && /^[0-9a-f]{40}$/i.test(sha)) return sha;
      }
    }
    return null;
  } catch {
    return null;
  }
}
