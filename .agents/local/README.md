# Project-Local Agent Rules (`.agents/local/`)

This directory belongs exclusively to this repository and is **never overwritten** by `.agents/sync.mjs pull` or `.agents/install.mjs`.

- Put project-specific notes, overrides, or private rules directly under `.agents/local/`.
- Put agnostic draft skills or hooks you want to promote to the Hub under `.agents/local/candidates/skills/<name>/SKILL.md` or `.agents/local/candidates/hooks/...`, then run:
  `node .agents/sync.mjs promote --include-local`
