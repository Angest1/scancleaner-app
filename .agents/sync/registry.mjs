import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

export const REGISTRY_SCHEMA_VERSION = 1;

export function normalizeFsPath(p) {
  return path.resolve(p).replace(/\\/g, '/');
}

export function pathKey(p) {
  const norm = normalizeFsPath(p);
  return process.platform === 'win32' ? norm.toLowerCase() : norm;
}

export function getRegistryPath() {
  if (process.env.AGENTS_REGISTRY_PATH && process.env.AGENTS_REGISTRY_PATH.trim()) {
    return path.resolve(process.env.AGENTS_REGISTRY_PATH.trim());
  }
  return path.join(os.homedir(), '.agents-skills-registry.json');
}

export function loadRegistry(defaultHubPath = '') {
  const file = getRegistryPath();
  if (!fs.existsSync(file)) {
    return {
      schemaVersion: REGISTRY_SCHEMA_VERSION,
      hubPath: defaultHubPath ? normalizeFsPath(defaultHubPath) : '',
      projects: [],
    };
  }
  try {
    const parsed = JSON.parse(fs.readFileSync(file, 'utf8'));
    return {
      schemaVersion: REGISTRY_SCHEMA_VERSION,
      hubPath: parsed.hubPath || (defaultHubPath ? normalizeFsPath(defaultHubPath) : ''),
      projects: Array.isArray(parsed.projects) ? parsed.projects : [],
    };
  } catch {
    return {
      schemaVersion: REGISTRY_SCHEMA_VERSION,
      hubPath: defaultHubPath ? normalizeFsPath(defaultHubPath) : '',
      projects: [],
    };
  }
}

export function saveRegistry(registry) {
  const file = getRegistryPath();
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const payload = {
    schemaVersion: REGISTRY_SCHEMA_VERSION,
    hubPath: registry.hubPath || '',
    projects: Array.isArray(registry.projects) ? registry.projects : [],
  };
  const tmp = `${file}.${process.pid}.${Date.now()}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(payload, null, 2) + '\n', 'utf8');
  fs.renameSync(tmp, file);
  return file;
}

export function registerProject({ hubPath = '', projectPath, name = '', lastSyncedCommit = '' }) {
  const normProj = normalizeFsPath(projectPath);
  const key = pathKey(normProj);
  const reg = loadRegistry(hubPath);
  if (hubPath) reg.hubPath = normalizeFsPath(hubPath);
  const projName = name || path.basename(normProj);
  const now = new Date().toISOString();
  const idx = reg.projects.findIndex((p) => pathKey(p.path) === key);
  if (idx >= 0) {
    reg.projects[idx] = {
      ...reg.projects[idx],
      name: projName,
      path: normProj,
      lastSyncedCommit: lastSyncedCommit || reg.projects[idx].lastSyncedCommit || '',
    };
  } else {
    reg.projects.push({
      name: projName,
      path: normProj,
      registeredAt: now,
      lastSyncedCommit: lastSyncedCommit || '',
    });
  }
  reg.projects.sort((a, b) => a.name.localeCompare(b.name));
  saveRegistry(reg);
  return reg;
}

export function unregisterProject(projectPath) {
  const key = pathKey(projectPath);
  const reg = loadRegistry();
  const before = reg.projects.length;
  reg.projects = reg.projects.filter((p) => pathKey(p.path) !== key);
  const removed = before - reg.projects.length;
  if (removed > 0) saveRegistry(reg);
  return { removed, registry: reg };
}

export function pruneRegistry() {
  const reg = loadRegistry();
  const kept = [];
  const removed = [];
  for (const proj of reg.projects) {
    if (proj.path && fs.existsSync(proj.path) && fs.statSync(proj.path).isDirectory()) {
      kept.push(proj);
    } else {
      removed.push(proj);
    }
  }
  if (removed.length > 0) {
    reg.projects = kept;
    saveRegistry(reg);
  }
  return { removed, kept };
}

export function listProjects() {
  return loadRegistry().projects;
}
