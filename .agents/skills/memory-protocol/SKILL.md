---
name: memory-protocol
description: Persistent, stack-agnostic agent memory lifecycle using a thin index (MEMORY.md), typed topic files (topics/*.md), ephemeral session handoffs (HANDOFF.md), verify-before-trust anchors, and anti-rot hygiene. Read before creating or editing any file under .agents/memory/.
metadata:
  pack: core
---

# Agent Memory Protocol (`MEMORY.md`, `topics/`, `HANDOFF.md`)

## Purpose & Scope

Maintain durable, low-noise, cross-session memory for autonomous coding agents and human engineers without causing context rot or leaking secrets. Memory data belongs exclusively to each project repository; the Hub distributes only this protocol, templates, and deterministic enforcement hooks.

## When to Use

- Before creating, updating, or pruning any file under `.agents/memory/`.
- Before context compaction (`PreCompact` hook or manual `node .agents/hooks/pre-compact.mjs`) or when pausing multi-session work.
- When recording a durable user preference, architectural invariant, settled decision, or verified debugging gotcha.
- When promoting a completely stack-agnostic learning from a project back to the Hub via `.agents/local/candidates/`.

## Preconditions & Inputs

- Read access to `.agents/memory/MEMORY.md`, `.agents/memory/topics/*.md`, and `.agents/local/HANDOFF.md` (when present).
- Live repository files referenced by topic `anchors` to verify claims before relying on them.
- Optional reference checklists: `references/memory-rules.md` and `references/compaction-handoff.md`.

## Discovery Phase

1. Read `.agents/memory/MEMORY.md` to see existing topics and avoid duplicating an entry.
2. Check `.agents/local/HANDOFF.md` (if present) for active multi-session goals, blockers, and pending verification commands.
3. Apply the **Verify-Before-Trust Protocol**: before acting on any topic in `.agents/memory/topics/`, check its `anchors` and `last_verified` date. If an anchored file no longer exists or changed after `last_verified`, inspect the live code first.

## Workflow & Method

### 1. Three-Layer Architecture

| Layer | Path | Git | Budget & Role |
|---|---|---|---|
| **1. Thin Index** | `.agents/memory/MEMORY.md` | Tracked | Strict `<= 150` lines (error at `> 180`). Contains **only** grouped 1-line Markdown links to `topics/*.md`. Never store prose paragraphs or code blocks here. |
| **2. Typed Topics** | `.agents/memory/topics/<slug>.md` | Tracked | Focused knowledge units loaded on demand (progressive disclosure). Every file requires valid YAML frontmatter and must be linked from `MEMORY.md`. |
| **3. Ephemeral Local State** | `.agents/local/HANDOFF.md` & `.agents/local/MEMORY.local.md` | Gitignored | `HANDOFF.md`: active in-progress goal, touched files, blockers, exact next step, and verification commands for resuming in a new session or another agent. `MEMORY.local.md`: private machine-local notes that must never be committed. |

### 2. Mandatory Topic Frontmatter

Every file in `.agents/memory/topics/<slug>.md` **must** start with valid YAML frontmatter:

```yaml
---
id: <kebab-case>
type: architecture | gotcha | decision | feedback
description: <1 short sentence for the MEMORY.md index>
last_verified: YYYY-MM-DD
anchors:
  - relative/path/to/related-file
---
```

Allowed `type` values:
- `architecture`: Structural invariants and the rationale behind module boundaries or runtime design.
- `gotcha`: Non-obvious bugs, tooling/infrastructure traps, and verified workarounds.
- `decision`: Concise ADRs — what was chosen, what was rejected, and why, to avoid repeating settled debates.
- `feedback`: Explicit user corrections and persistent workflow or style preferences.

### 3. Pre-Compaction & End-of-Session Handoff

Before context compaction (`PreCompact` hook or manual `node .agents/hooks/pre-compact.mjs`) or when pausing multi-session work:
1. Update `.agents/local/HANDOFF.md` with the active objective, modified files, blockers, exact next step, and runnable verification commands.
2. Flush any newly verified `gotcha`, `decision`, `feedback`, or `architecture` insight into `.agents/memory/topics/<slug>.md` and add a 1-line link in `.agents/memory/MEMORY.md`.
3. Never leave durable learnings solely in volatile chat history. See `references/compaction-handoff.md`.
4. The handoff is gitignored and cannot be regenerated. Rewrite it atomically (new file, then replace; OPS-04.17). The `gate-reads` and `heavy-command-guard` hooks keep a dated copy of the previous version in `.agents/local/handoff-respaldos/` (last 20) and refuse a write that carries a secret; refer to a secret by its name and where it is configured.
5. Helper scripts the next session needs go to `.agents/local/scripts/`, never only in a session scratchpad, and the handoff names each one with its path.

### 4. Promoting Agnostic Learnings to the Hub

If you record a `gotcha` or pattern that applies to **any** project (completely decoupled from the current repository, company names, internal domains, or secrets):
1. Author a clean, stack-agnostic draft under `.agents/local/candidates/skills/<name>/SKILL.md` (or `.agents/local/candidates/hooks/...`).
2. Notify the user that they can promote it to the Hub with `node .agents/sync.mjs promote --include-local`.

## Outputs & Artifacts

- `.agents/memory/MEMORY.md`: thin, grouped index (`<= 150` lines) with 1-line links to `topics/*.md`.
- `.agents/memory/topics/<slug>.md`: typed, anchored knowledge files with valid YAML frontmatter.
- `.agents/local/HANDOFF.md`: gitignored session handoff for resuming work cleanly.
- `.agents/local/candidates/...`: optional stack-agnostic drafts ready for Hub promotion.

## Safe Actions & Guardrails

### Strict Write Policy (Save vs. Never Save)

- **ALWAYS SAVE**:
  - Explicit user corrections and durable preferences (`type: feedback`).
  - Root causes of hard-to-diagnose bugs and verified workarounds (`type: gotcha`).
  - Settled architectural choices and the rejected alternatives with reasons (`type: decision`).
  - Real external constraints: API quirks, deployment limits, environment requirements (`type: architecture` or `gotcha`).
- **NEVER SAVE**:
  - Secrets, API keys, tokens, passwords, private keys, connection strings with credentials, or PII.
  - Directory trees or file listings derivable from the filesystem.
  - Copied source code derivable with grep/file reads (reference file paths in `anchors` instead; fenced code blocks `> 25` lines are flagged).
  - Git history or commit summaries derivable from `git log`.
  - Temporary in-progress task checklists (those belong exclusively in `.agents/local/HANDOFF.md`).
  - Generic engineering rules already covered by another `.agents/skills/*/SKILL.md`.

See `references/memory-rules.md` for full classification and anti-rot criteria.

## Validation & Verification

Editing `.agents/memory/**/*.md` is gated by `.agents/hooks/gate-reads.mjs` (`Read-Before-Write`) and audited by `.agents/hooks/rules/memory.mjs`:
- `memory-index-line-limit` (warn `> 150`, error `> 180` lines in `MEMORY.md`)
- `memory-index-broken-links` (error on broken `topics/*.md` links in `MEMORY.md`)
- `memory-orphan-topics` (warn on unindexed `topics/*.md` files)
- `memory-topic-frontmatter` (error on missing/invalid YAML frontmatter)
- `memory-no-secrets` (error on credentials/tokens in `.agents/memory/**` and `.agents/local/HANDOFF.md` / `MEMORY.local.md`)
- `memory-no-code-dump` (warn on fenced code blocks `> 25` lines)
- `memory-stale-anchor` (warn on anchor paths that no longer exist on disk)

Run `node .agents/hooks/audit-rules.mjs --changed` after editing memory files to verify zero hygiene errors.

## Failure Handling & Rollback

- **Stale or broken anchor**: inspect the live codebase; update `anchors` and `last_verified` if the rule still holds, or delete the obsolete topic and remove its link from `MEMORY.md`.
- **Accidental secret written**: remove it immediately from `.agents/memory/` or `.agents/local/`, rewrite git history if committed, and rotate the exposed credential (`key-hygiene`).
- **Index bloat (`> 150` lines)**: merge overlapping topics and prune obsolete entries instead of raising the line budget.

## Success Criteria

- `MEMORY.md` stays `<= 150` lines with zero broken links and zero orphan topics.
- Every topic has valid frontmatter, real on-disk `anchors`, and an accurate `last_verified` date.
- Zero secrets, PII, or large code dumps exist in memory or handoff files.
- `node .agents/hooks/audit-rules.mjs --changed` reports zero memory-domain errors.

## Anti-Patterns & Traps

- **Treating memory as gospel**: acting on a topic without checking its `anchors` against live code.
- **Dumping task checklists into `MEMORY.md`**: ephemeral progress belongs in `.agents/local/HANDOFF.md`, never in tracked memory.
- **Pasting implementation code**: bloats context and goes stale immediately; cite file paths in `anchors` instead.
- **Duplicating Hub skills**: restating generic engineering rules that already live in `.agents/skills/*/SKILL.md`.

## Lightweight Variant

For a single verified `feedback` or `gotcha` insight: create `.agents/memory/topics/<slug>.md` with valid frontmatter and at least one real `anchor`, add its 1-line link to `.agents/memory/MEMORY.md`, and run `node .agents/hooks/audit-rules.mjs --changed`.
