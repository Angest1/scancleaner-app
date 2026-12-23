const FAKE_GH_TOKEN = 'ghp_' + '1234567890abcdef1234567890abcdef1234';

const OVERSIZED_INDEX = [
  '# Project Memory Index',
  ...Array.from({ length: 185 }, (_, i) => `- Entry ${i + 1}`),
].join('\n');

const LONG_CODE_BLOCK = [
  '---',
  'id: code-dump-sample',
  'type: gotcha',
  'description: Sample topic with oversized fenced code block.',
  'last_verified: 2026-12-14',
  'anchors:',
  '  - src/index.js',
  '---',
  '',
  '# Code Dump Sample',
  '```js',
  ...Array.from({ length: 30 }, (_, i) => `const line${i + 1} = ${i + 1};`),
  '```',
  '',
].join('\n');

export const MEMORY_FIXTURES = [
  {
    ruleId: 'memory-index-line-limit',
    file: '.agents/memory/MEMORY.md',
    dirty: OVERSIZED_INDEX,
    dirtyLine: 181,
    clean: '# Project Memory Index\n\n## Gotchas\n- [Sample](topics/sample.md) — Short summary.\n',
    setupFiles: {
      '.agents/memory/topics/sample.md': '---\nid: sample\ntype: gotcha\ndescription: Short.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
  {
    ruleId: 'memory-index-broken-links',
    file: '.agents/memory/MEMORY.md',
    dirty: '# Project Memory Index\n\n- [Broken](topics/missing-topic.md) — Does not exist.\n',
    dirtyLine: 3,
    clean: '# Project Memory Index\n\n- [Valid](topics/valid-topic.md) — Exists on disk.\n',
    setupFiles: {
      '.agents/memory/topics/valid-topic.md': '---\nid: valid-topic\ntype: decision\ndescription: Valid.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
  {
    ruleId: 'memory-orphan-topics',
    file: '.agents/memory/MEMORY.md',
    dirty: '# Project Memory Index\n\n## Gotchas\n',
    dirtyLine: 1,
    clean: '# Project Memory Index\n\n## Gotchas\n- [Indexed](topics/orphan-check.md) — Linked properly.\n',
    setupFiles: {
      '.agents/memory/topics/orphan-check.md': '---\nid: orphan-check\ntype: gotcha\ndescription: Orphan test.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
  {
    ruleId: 'memory-topic-frontmatter',
    file: '.agents/memory/topics/bad-fm.md',
    dirty: '---\nid: Invalid ID\ntype: unknown\n---\n\n# Broken frontmatter\n',
    dirtyLine: 1,
    clean: '---\nid: good-fm\ntype: architecture\ndescription: Valid topic metadata.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n\n# Good\n',
    setupFiles: {
      '.agents/memory/MEMORY.md': '# Index\n- [Bad](topics/bad-fm.md) — linked.\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
  {
    ruleId: 'memory-no-secrets',
    file: '.agents/memory/topics/leak.md',
    dirty: `---\nid: leak\ntype: gotcha\ndescription: Secret leak.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n\nToken: ${FAKE_GH_TOKEN}\n`,
    dirtyLine: 10,
    clean: '---\nid: leak\ntype: gotcha\ndescription: Safe env reference.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n\nUse `process.env.GITHUB_TOKEN`.\n',
    setupFiles: {
      '.agents/memory/MEMORY.md': '# Index\n- [Leak](topics/leak.md) — linked.\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
  {
    ruleId: 'memory-no-code-dump',
    file: '.agents/memory/topics/code-dump.md',
    dirty: LONG_CODE_BLOCK,
    dirtyLine: 11,
    clean: '---\nid: code-dump-sample\ntype: gotcha\ndescription: Concise snippet.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n\n```js\nconst ok = true;\n```\n',
    setupFiles: {
      '.agents/memory/MEMORY.md': '# Index\n- [Dump](topics/code-dump.md) — linked.\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
  {
    ruleId: 'memory-stale-anchor',
    file: '.agents/memory/topics/stale.md',
    dirty: '---\nid: stale\ntype: decision\ndescription: Stale anchor.\nlast_verified: 2026-12-14\nanchors:\n  - src/deleted-file.js\n---\n\n# Stale\n',
    dirtyLine: 7,
    clean: '---\nid: stale\ntype: decision\ndescription: Live anchor.\nlast_verified: 2026-12-14\nanchors:\n  - src/index.js\n---\n\n# Live\n',
    setupFiles: {
      '.agents/memory/MEMORY.md': '# Index\n- [Stale](topics/stale.md) — linked.\n',
      'src/index.js': 'export const ok = true;\n',
    },
  },
];
