# Pre-Compaction & End-of-Session Handoff Protocol

## When to Run This Protocol

Execute this protocol whenever:
- The `PreCompact` hook (`.agents/hooks/pre-compact.mjs`) fires before conversation compaction.
- You run `node .agents/hooks/pre-compact.mjs` manually before ending or switching sessions.
- You pause a multi-step task so another session or agent can resume cleanly.

## Step-by-Step Flush Procedure

### 1. Capture Ephemeral State in `.agents/local/HANDOFF.md`
Overwrite `.agents/local/HANDOFF.md` (it is gitignored and ephemeral) with:
- **Current Goal**: 1–2 sentences describing the active objective and acceptance criteria.
- **Files Touched**: Exact relative paths created or modified, with a short note on what changed.
- **Blockers / Open Decisions**: Unresolved questions, failing checks, or external dependencies.
- **Exact Next Step**: The single concrete action the next session should take first (file, function, or command).
- **Verification Commands**: Exact commands to prove the work passes (tests, lint, build).

Keep `HANDOFF.md` concise (`< 60` lines) and **free of secrets or tokens**. When a task finishes completely, clear `HANDOFF.md` back to the starter template or delete it so `session-start.mjs` stops alerting on stale handoffs.

### 2. Persist Durable Learnings in `.agents/memory/`
Scan the session for insights that must survive beyond this task:
- Did the user correct your approach or state a durable preference? -> `type: feedback`
- Did you uncover a non-obvious bug, OS/tooling trap, or workaround? -> `type: gotcha`
- Did you finalize a design choice and discard alternatives? -> `type: decision`
- Did you establish or discover a core structural invariant? -> `type: architecture`

For each durable learning:
1. Create or update `.agents/memory/topics/<slug>.md` with valid YAML frontmatter (`id`, `type`, `description`, `last_verified`, `anchors`).
2. Add or update its 1-line link in `.agents/memory/MEMORY.md`.
3. Never leave durable learnings solely in chat history or inside `HANDOFF.md`.

### 3. Verify Memory Hygiene
Run the deterministic auditor on touched memory files before concluding:
```bash
node .agents/hooks/audit-rules.mjs --files .agents/memory/MEMORY.md .agents/local/HANDOFF.md
```
Fix any errors (`memory-index-line-limit`, `memory-index-broken-links`, `memory-topic-frontmatter`, `memory-no-secrets`) before finishing.
