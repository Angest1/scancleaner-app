#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { emitContext, parseHookEvent } from './lib/harness.mjs';

const MAX_FILES_SHOWN = 20;

export function getModifiedWorkspaceFiles(projectRoot) {
  if (!fs.existsSync(path.join(projectRoot, '.git'))) return [];
  try {
    const out = execFileSync('git', ['status', '--porcelain', '-uall'], {
      cwd: projectRoot,
      encoding: 'utf8',
      timeout: 1500,
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    const tracked = [];
    const untracked = [];
    for (const raw of out.split(/\r?\n/)) {
      const line = raw.trimEnd();
      if (!line) continue;
      const status = line.slice(0, 2);
      const file = line.slice(3).trim();
      if (!file) continue;
      if (status === '??') untracked.push(file);
      else tracked.push(file);
    }
    return [...tracked, ...untracked];
  } catch {
    return [];
  }
}

export function buildPreCompactMessage(projectRoot) {
  const modified = getModifiedWorkspaceFiles(projectRoot);
  const hasMemoryIndex = fs.existsSync(path.join(projectRoot, '.agents', 'memory', 'MEMORY.md'));
  const lines = [
    '[PRE-COMPACT MEMORY FLUSH PROTOCOL]',
    'El contexto está por compactarse o finalizar. NO dejes aprendizajes ni estado de trabajo solo en el historial volátil del chat:',
    '1. Guarda el estado actual, bloqueos, comandos de verificación y siguiente paso exacto en ".agents/local/HANDOFF.md".',
    hasMemoryIndex
      ? '2. Persiste cualquier gotcha, decision, feedback o architecture nuevo y verificado en ".agents/memory/topics/<slug>.md" y enlázalo en ".agents/memory/MEMORY.md" (<= 150 líneas).'
      : '2. Si descubriste un gotcha, decision, feedback o architecture duradero, créalo en ".agents/memory/topics/<slug>.md" e indícalo en ".agents/memory/MEMORY.md".',
    '3. Nunca guardes secretos, tokens, PII ni bloques de código largos (> 25 líneas); referencia rutas reales en anchors.',
    '4. Verifica higiene: node .agents/hooks/audit-rules.mjs --files .agents/memory/MEMORY.md .agents/local/HANDOFF.md',
  ];

  if (modified.length > 0) {
    const shown = modified.slice(0, MAX_FILES_SHOWN);
    lines.push('', `Archivos modificados detectados en el workspace (${modified.length}):`);
    for (const file of shown) {
      lines.push(`- ${file}`);
    }
    if (modified.length > MAX_FILES_SHOWN) {
      lines.push(`- ... (+${modified.length - MAX_FILES_SHOWN} más)`);
    }
  } else {
    lines.push('', 'Workspace sin cambios sin commitear detectados (o fuera de un repositorio Git).');
  }

  return lines.join('\n');
}

function main() {
  const ev = parseHookEvent();
  const msg = buildPreCompactMessage(ev.projectRoot);
  emitContext(ev.harness, msg, 'PreCompact');
}

if (
  import.meta.url === `file://${process.argv[1]?.replace(/\\/g, '/')}` ||
  process.argv[1]?.endsWith('pre-compact.mjs')
) {
  main();
}
