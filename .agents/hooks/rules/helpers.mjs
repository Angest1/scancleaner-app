export function isCommentLine(line) {
  const t = line.trim();
  return (
    t.startsWith('//') ||
    t.startsWith('#') ||
    t.startsWith('*') ||
    t.startsWith('/*') ||
    t.startsWith('<!--')
  );
}

export function isTestFile(relPath) {
  return /(?:^|\/)(?:__tests__|tests?|spec)\/|\.(?:test|spec)\.[^/]+$|(?:^|\/)test_[^/]+\.py$|_test\.(?:go|py)$|Tests?\.(?:php|java|kt|cs)$/.test(
    relPath,
  );
}

export function scanLines(ctx, regex, ruleMeta, opts = {}) {
  const findings = [];
  const skipComments = opts.skipComments !== false;
  for (let i = 0; i < ctx.lines.length; i += 1) {
    const line = ctx.lines[i];
    if (skipComments && isCommentLine(line)) continue;
    if (opts.filter && !opts.filter(line, i, ctx)) continue;
    if (regex.test(line)) {
      findings.push({
        ruleId: ruleMeta.id,
        line: i + 1,
        severity: ruleMeta.severity,
        source: ruleMeta.source,
        message: ruleMeta.message,
        fix: ruleMeta.fix,
      });
      if (opts.once) break;
    }
  }
  return findings;
}
