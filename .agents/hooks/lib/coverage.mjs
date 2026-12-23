import { getAllStaticRuleIds } from '../rules/index.mjs';

export function buildCoverageReport(catalog, manifest) {
  const activeStaticIds = getAllStaticRuleIds();
  const byDomain = {};
  const bySource = {};
  const totals = {
    rules: 0,
    staticCode: 0,
    staticStructure: 0,
    gateAndChecklist: 0,
    implementedStatic: 0,
    missingStatic: [],
  };

  for (const r of catalog.rules || []) {
    totals.rules += 1;
    if (!byDomain[r.domain]) {
      byDomain[r.domain] = { total: 0, staticCode: 0, staticStructure: 0, gate: 0 };
    }
    if (!bySource[r.source]) {
      bySource[r.source] = { total: 0, static: 0, gate: 0 };
    }
    byDomain[r.domain].total += 1;
    bySource[r.source].total += 1;

    if (r.enforcement === 'static-code') {
      totals.staticCode += 1;
      byDomain[r.domain].staticCode += 1;
      bySource[r.source].static += 1;
      if (activeStaticIds.has(r.id)) totals.implementedStatic += 1;
      else totals.missingStatic.push(r.id);
    } else if (r.enforcement === 'static-structure') {
      totals.staticStructure += 1;
      byDomain[r.domain].staticStructure += 1;
      bySource[r.source].static += 1;
      if (activeStaticIds.has(r.id)) totals.implementedStatic += 1;
      else totals.missingStatic.push(r.id);
    } else {
      totals.gateAndChecklist += 1;
      byDomain[r.domain].gate += 1;
      bySource[r.source].gate += 1;
    }
  }

  const skillsIndexed = new Set();
  const remsIndexed = new Set();
  for (const cfg of Object.values(manifest.domains || {})) {
    for (const s of cfg.skills || []) skillsIndexed.add(s);
    for (const r of cfg.remediations || []) remsIndexed.add(r);
  }

  return {
    totals,
    skillsIndexedCount: skillsIndexed.size,
    remediationsIndexedCount: remsIndexed.size,
    byDomain,
    bySource,
  };
}

export function formatCoverageTable(report) {
  const { totals, byDomain, skillsIndexedCount, remediationsIndexedCount } = report;
  const staticTotal = totals.staticCode + totals.staticStructure;
  const pctStatic = totals.rules ? ((staticTotal / totals.rules) * 100).toFixed(1) : '0.0';
  const pctGate = totals.rules ? ((totals.gateAndChecklist / totals.rules) * 100).toFixed(1) : '0.0';

  const lines = [
    '=== Deterministic Compliance Coverage Report ===',
    `Skills indexed: ${skillsIndexedCount} | Remediations indexed: ${remediationsIndexedCount} | Total catalog rules: ${totals.rules}`,
    `Static engine: ${staticTotal} (${pctStatic}% -> static-code: ${totals.staticCode}, static-structure: ${totals.staticStructure}, active in rules/index.mjs: ${totals.implementedStatic}/${staticTotal})`,
    `Read-Before-Write + Stop checklist: ${totals.gateAndChecklist} (${pctGate}%)`,
    '',
    'Domain'.padEnd(18) + 'Total'.padStart(7) + 'Static-Code'.padStart(13) + 'Static-Struct'.padStart(15) + 'Gate/Check'.padStart(12) + 'Static %'.padStart(10),
    '-'.repeat(75),
  ];

  for (const [dom, s] of Object.entries(byDomain)) {
    const st = s.staticCode + s.staticStructure;
    const pct = s.total ? `${((st / s.total) * 100).toFixed(0)}%` : '0%';
    lines.push(
      dom.padEnd(18) +
        String(s.total).padStart(7) +
        String(s.staticCode).padStart(13) +
        String(s.staticStructure).padStart(15) +
        String(s.gate).padStart(12) +
        pct.padStart(10),
    );
  }
  if (totals.missingStatic.length > 0) {
    lines.push('', `MISSING STATIC IMPLEMENTATIONS: ${totals.missingStatic.join(', ')}`);
  }
  return lines.join('\n');
}
