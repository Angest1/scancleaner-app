<!-- BEGIN AGENT-SKILLS -->
## Deterministic Agent Skills Compliance (`.agents/hooks/`)

Blocking `Read-Before-Write` and static rule enforcement is active via `.agents/hooks/`.
Read the `requiredReads` for `global` + the target domain before editing any file:

- **global**: `AGENTS.md`, `.agents/skills/adaptive-workflow/SKILL.md`
- **ui-ux**: `.agents/skills/design-baseline/SKILL.md`, `.agents/skills/ui-ux-core/SKILL.md`
- **security**: `.agents/skills/hardening-baseline/SKILL.md`, `.agents/skills/key-hygiene/SKILL.md`, `.agents/skills/input-hardening/SKILL.md`
- **legal-privacy**: `.agents/skills/compliance-scoping/SKILL.md`, `.agents/skills/third-party-privacy/SKILL.md`, `.agents/skills/tracking-consent/SKILL.md`
- **ops-devops**: `.agents/skills/container-vps-hardening/SKILL.md`, `.agents/skills/destructive-operations/SKILL.md`, `.agents/skills/containerize-shared-host/SKILL.md`, `.agents/skills/machine-budget/SKILL.md`
- **testing**: `.agents/skills/test-integrity/SKILL.md`, `.agents/skills/test-evidence/SKILL.md`
- **growth**: `.agents/skills/growth-baseline/SKILL.md`, `.agents/skills/google-analytics/SKILL.md`, `.agents/skills/seo-search-console/SKILL.md`
- **integrations**: `.agents/skills/meta-platform/SKILL.md`, `.agents/skills/ai-providers/SKILL.md`, `.agents/skills/ai-chatbots/SKILL.md`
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

Verify manually: `node .agents/hooks/audit-rules.mjs --changed`
<!-- END AGENT-SKILLS -->
