<!-- BEGIN AGENT-SKILLS -->
## Deterministic Agent Skills Compliance (`.agents/hooks/`)

Blocking `Read-Before-Write` and static rule enforcement is active via `.agents/hooks/`.
Read the `requiredReads` for `global` + the target domain before editing any file:

- **global**: `AGENTS.md`, `.agents/skills/adaptive-workflow/SKILL.md`
- **ui-ux**: `.agents/skills/design-baseline/SKILL.md`, `.agents/skills/ui-ux-core/SKILL.md`
- **security**: `.agents/skills/hardening-baseline/SKILL.md`
- **legal-privacy**: `.agents/skills/compliance-scoping/SKILL.md`
- **ops-devops**: `.agents/skills/container-vps-hardening/SKILL.md`, `.agents/skills/destructive-operations/SKILL.md`
- **testing**: `.agents/skills/test-integrity/SKILL.md`
- **growth**: `.agents/skills/growth-baseline/SKILL.md`, `.agents/skills/google-analytics/SKILL.md`, `.agents/skills/seo-search-console/SKILL.md`
- **integrations**: `.agents/skills/ai-providers/SKILL.md`
- **mobile-desktop**: `.agents/skills/android-hardening/SKILL.md`, `.agents/skills/desktop-app-hardening/SKILL.md`, `.agents/skills/local-privilege-ipc/SKILL.md`
- **games-web**: `.agents/skills/web-game-dev/SKILL.md`
- **games-desktop**: `.agents/skills/desktop-game-dev/SKILL.md`
- **games-pipeline**: `.agents/skills/procedural-game-pipeline/SKILL.md`
- **memory**: `.agents/skills/memory-protocol/SKILL.md`

### Persistent Agent Memory (`.agents/memory/`)
- Index: `.agents/memory/MEMORY.md` (`<= 150` lines) -> links to `.agents/memory/topics/*.md` | Handoff: `.agents/local/HANDOFF.md`.
- Protocol (required before editing memory): `.agents/skills/memory-protocol/SKILL.md`.

### Code Exploration
- Before exploring an unfamiliar area, searching the whole repository or refactoring exported symbols: `.agents/skills/pingelo-mcp/SKILL.md`.

### Low-Noise Builds & Docker Dev-Loop
- Wrap noisy build/test commands with `node .agents/scripts/pingelo-exec.mjs -- <cmd>` (strips ANSI/progress noise, redacts secrets, saves `.pingelo-cache/logs/*.raw.log`).
- Prefer low-noise native flags (`vitest run --reporter=dot`, `pytest -q --tb=short`, `cargo test -q`, `docker compose logs --tail=60 --since=2m --no-log-prefix`) and `compose.override.yml` (`develop.watch`) over full container rebuilds; see `.agents/skills/reframe-app/references/docker-dev-loop.md`.

Verify manually: `node .agents/hooks/audit-rules.mjs --changed`
<!-- END AGENT-SKILLS -->
