# Memory Rules & Anti-Rot Hygiene

## 1. Decision Tree: Where Does This Information Go?

1. **Is it secret, sensitive, or machine-specific?**
   - Secret / credential / PII -> **DO NOT STORE** anywhere in `.agents/memory/` or `.agents/local/HANDOFF.md`. Use `.env` or a secret vault.
   - Non-secret local machine note (e.g., local port override, custom WSL path) -> `.agents/local/MEMORY.local.md` (gitignored).
2. **Is it temporary state for the current task?**
   - Current goal, half-finished edits, next step, test command to resume -> `.agents/local/HANDOFF.md` (gitignored).
3. **Is it derivable from the repository in seconds?**
   - File tree, function signatures, git history, package versions -> **DO NOT STORE**. Read the source or run `git log` / grep.
4. **Is it already covered by a Hub skill (`.agents/skills/*/SKILL.md`)?**
   - Generic best practice -> **DO NOT DUPLICATE** in project memory.
5. **Is it a durable, project-specific truth?**
   - Write a focused topic in `.agents/memory/topics/<slug>.md` with valid frontmatter and add a single-line link in `.agents/memory/MEMORY.md`.

## 2. Topic Types & Examples

| Type | Use For | Good Example | Bad Example |
|---|---|---|---|
| `architecture` | Non-obvious invariants, boundaries, runtime contracts | "Tenant RLS requires `SET LOCAL app.tenant_id` inside every transaction; pooled connections reset outside transactions." | "We use PostgreSQL and Express." |
| `gotcha` | Verified bugs, tooling/OS traps, subtle workarounds | "Windows PowerShell 5.1 breaks on `&&`; always chain commands with `;` and check `$LASTEXITCODE`." | "Tests failed once yesterday." |
| `decision` | Settled choices + rejected alternatives | "Chose SQLite WAL over Redis for job queue; Redis rejected to avoid extra container on single VPS." | "We should consider Redis later." |
| `feedback` | Explicit user corrections and persistent preferences | "User prefers concise Spanish summaries and zero unrequested refactoring outside the assigned diff." | "User said thanks." |

## 3. Keeping `MEMORY.md` Thin (`<= 150` Lines)

`MEMORY.md` is injected at the start of every session by `.agents/hooks/session-start.mjs`. Every extra line consumes tokens on every session:
- Use **one line per topic** as a Markdown link to `topics/<slug>.md` followed by a 1-sentence description.
- Group links under at most 4 headings (`Architecture`, `Gotchas`, `Decisions`, `Feedback`).
- Never paste code snippets, tables of logs, or multi-line explanations into `MEMORY.md`.
- If `MEMORY.md` approaches 130 lines, merge overlapping topics and prune obsolete entries.

## 4. Anti-Rot & Anchor Maintenance

- **Anchor Hygiene**: Every topic must list at least one real relative file path in `anchors` (e.g., `src/db/pool.ts`, `Dockerfile`, `AGENTS.md`). Avoid listing directories unless no single file represents the boundary.
- **Verify-Before-Trust**: Whenever an anchor file changed after `last_verified`, verify the claim against the live code before relying on it. Update `last_verified: YYYY-MM-DD` after confirming accuracy.
- **Stale Anchors**: If `memory-stale-anchor` warns that an anchor path no longer exists, either update `anchors` to the renamed/moved file or delete the obsolete topic and remove its link from `MEMORY.md`.
- **No Code Dumps**: Reference file paths and symbol names instead of pasting implementation blocks. Fenced code blocks over 25 lines trigger `memory-no-code-dump`.

## 5. Cross-Project Promotion

When a `gotcha` or `architecture` insight is completely stack-agnostic and useful across repositories:
1. Strip all project names, internal URLs, domain terms, and file paths.
2. Save a clean draft in `.agents/local/candidates/skills/<name>/SKILL.md` (or `.agents/local/candidates/hooks/...`).
3. Inform the user to run `node .agents/sync.mjs promote --include-local`.
