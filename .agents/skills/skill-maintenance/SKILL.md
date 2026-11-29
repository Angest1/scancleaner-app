---
name: skill-maintenance
description: Keep repository skills, AGENTS.md rules, and technical knowledge synchronized with evolving codebases, including project skills that record how this repository implements a base skill. Read when creating, modifying, splitting, or deprecating skills, when changing code that a skill documents, or when building a feature that a base skill covers.
---

# Living Skill Maintenance Skill

## Purpose & Scope

Maintain the health, accuracy, modularity, and operational readiness of the repository's skill ecosystem and `AGENTS.md` operating instructions. This skill ensures that engineering skills remain living, actionable knowledge assets synchronized with code changes in the same commit.

Skills live in two layers. **Base skills** come from the shared library and are never edited in place. **Project skills** (`metadata.kind: project`) record how this repository implements a base skill: files, rules, deviations, accepted risks, manual steps and traps. Knowledge flows both ways: the base seeds the project, and generic lessons learned here go back to the library as upstream candidates.

## When to Use

- When an architectural change, new module, or convention is introduced to the codebase.
- When an existing skill contains outdated commands, obsolete API references, or incorrect rules.
- When stable, reusable technical knowledge emerges that warrants a new skill in `.agents/skills/<name>/SKILL.md`.
- When consolidating, splitting, or deprecating existing skills.
- When updating the root `AGENTS.md` knowledge map.
- When a feature covered by a base skill is built or changed (create or update its project skill).
- When code listed in a project skill's `## Files` section changes (run the sync check).

## Preconditions & Inputs

- Proposed or implemented codebase modifications.
- Existing skills in `.agents/skills/` and `AGENTS.md`.
- Standard skill authoring guidelines (from `docs/skill-authoring.md`).

## Discovery Phase

1. **Audit Existing Skills**: Scan `.agents/skills/` and `AGENTS.md` to identify existing skills and trigger descriptions.
2. **Detect Drift**: Identify differences between what a skill describes and how the current code behaves.
3. **Identify Overlaps & Gaps**: Determine whether new knowledge fits into an existing skill or requires creating a new specialized skill.
4. **Classify Layers**: List skills with `metadata.kind: project` (project skills) and the base skills they `extend`. Run `bash .agents/audit/skill-sync.sh changed` to see which project skills the current changes may have made stale.

## Workflow & Method

```mermaid
flowchart TD
    A["Codebase Change / Knowledge Discovery"] --> B["Identify Impacted Skills or New Domain"]
    B --> C["Check AGENTS.md Knowledge Map"]
    C --> D["Update Existing Skill OR Author New Skill (.agents/skills/<name>/SKILL.md)"]
    D --> E["Ensure Agnosticism & Standard Sections"]
    E --> F["Update AGENTS.md Table with Trigger Rule"]
    F --> G["Commit Skill Changes Alongside Code (Same Commit)"]
```

1. **Apply the Living Synchronization Rule**:
   * Always update skills and `AGENTS.md` in the **SAME COMMIT / PULL REQUEST** that changes the underlying code.
   * Never defer skill maintenance to future "cleanup" tasks.
2. **Apply the Project Skill Protocol** (when the change touches a subsystem a base skill covers):
   * Create or update the project skill from `.agents/templates/project-skill.md`; set `extends` to the base skill.
   * Fill `Purpose and scope`, `Files` (real paths and responsibilities), `Rules` (contracts and the reason behind non-obvious constraints), `Control coverage` (one row per control of the base skill: `met` with evidence, or `partial`, `gap`, `accepted`, `n/a` with a note), `Accepted residual risk`, `Manual steps`, `Common errors / traps`.
   * Never edit an installed base skill to record local behavior; put it in the project skill.
   * Record generic lessons (a missing control, a trap, a better recipe) under `## Upstream candidates` as `- [ ] <base-skill>: <lesson> (evidence: ...)`.
   * Run `bash .agents/audit/skill-sync.sh lint` and `refs`. If a skill is reported stale but the change does not alter its behavior, acknowledge it with the commit trailer `Skill-Sync: <name> (reason)` instead of editing it.
3. **Follow Standard Skill Structure**:
   * Every skill in `.agents/skills/<name>/SKILL.md` must include YAML frontmatter (`name`, `description`). Universal skills carry all twelve standard sections below. Project-specific domain skills (one subsystem of one codebase) need only the core set defined in `docs/skill-authoring.md`, and should spend their length on the real invariants, file locations, and traps of that subsystem:
     * `Purpose & Scope`
     * `When to Use`
     * `Preconditions & Inputs`
     * `Discovery Phase`
     * `Workflow & Method`
     * `Outputs & Artifacts`
     * `Safe Actions & Guardrails`
     * `Validation & Verification`
     * `Failure Handling & Rollback`
     * `Success Criteria`
     * `Anti-Patterns & Traps`
     * `Lightweight Variant`
4. **Maintain Strict Agnosticism** (universal skills only; project skills name real paths and symbols):
   * Keep skills universally applicable across languages and frameworks unless intentionally creating a project-specific domain skill.
   * Treat specific tools (e.g., `npm`, `cargo`, `docker`) strictly as illustrative examples.
5. **Update the AGENTS.md Knowledge Map**:
   * Whenever adding, renaming, or removing a skill, update the "Read it when you are about to..." table in `AGENTS.md` immediately.
6. **Prune Stale & Deprecated Guidance**:
   * If a pattern or technology is removed from the project, delete the corresponding rule from the skill. The implemented codebase wins.

## Outputs & Artifacts

- **Updated / Created Skill Files**: Well-structured `.agents/skills/<name>/SKILL.md`.
- **Synchronized AGENTS.md**: Up-to-date knowledge routing table.

## Safe Actions & Guardrails

- **Document Only What Exists**: Never document speculative, experimental, or unverified rules.
- **Maintain English Standard**: All skills must be written in clear, concise technical English.
- **Keep Skills Modular**: Avoid creating massive monolithic skills that cover unrelated domains.
- **Never Hide a Gap**: Do not delete a control coverage row to make a gap disappear; mark it `gap` or `accepted` with the reason.
- **Evidence Over Claims**: A `met` row names a path or test that proves it; do not mark `met` from memory.

## Validation & Verification

- Check that the skill's trigger description in `AGENTS.md` clearly directs agents to the skill.
- Verify that all relative links and file references within the skill are valid.
- Run through the agnosticism checklist in `docs/agnosticism-audit.md` (universal skills).
- Run `bash .agents/audit/skill-sync.sh lint` and `refs` after editing a project skill, and `changed` before finishing a task; paste the output in the report.

## Failure Handling & Rollback

- If a skill becomes confusing or overly verbose: refactor and simplify according to the standard template.
- If duplicate rules exist across multiple skills: centralize in the primary authoritative skill and cross-reference.

## Success Criteria

- Skills and code are 100% aligned with zero contradictions.
- `AGENTS.md` routing table covers all active skills.
- New engineers or autonomous agents can immediately execute tasks using the updated skill instructions.

## Anti-Patterns & Traps

- **Write-and-Forget Documentation**: Creating a skill once and never updating it when code evolves.
- **Splitting Commits**: Committing code changes in one PR and skill updates in a separate later PR.
- **Vague Trigger Conditions**: Writing triggers like "Read for any coding task" instead of specific action triggers.
- **Contradicting Truth**: Having `AGENTS.md` say one thing while the implemented code does the opposite.
- **Editing the Base in Place**: Local changes inside an installed base skill are skipped or overwritten on the next install; use a project skill.
- **Coverage Theater**: Rows marked `met` with no evidence, or a project skill that restates the base instead of recording what this repository does.
- **Silent Acknowledgement**: Using the `Skill-Sync` trailer to skip updating a skill whose behavior did change.

## Lightweight Variant

For small convention updates:
- Add or edit 1-2 bullet points in the relevant skill, update `AGENTS.md` if the trigger changed, commit with the code change.
- For a refactor that changes no behavior in a project skill's scope: commit with `Skill-Sync: <name> (refactor only)`.
