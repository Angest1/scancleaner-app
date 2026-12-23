---
name: phase-orchestration
description: Turn an approved plan into phases executed in separate agent sessions - one phase per session, explicit dependencies, a single writer per file set, a self-contained prompt, handoff file and validation report per phase, independent verification by the orchestrator before a phase closes, mandatory user stop points for secrets, deployments and irreversible actions, and resumption from repository state instead of conversation memory. Read after planning, before running a multi-session build.
---

# Phase Orchestration Skill

## Purpose & Scope

Run a large plan as a sequence of bounded sessions without losing control of quality or state. Long single sessions degrade (context fills, early decisions are forgotten, verification gets skipped); parallel sessions without rules overwrite each other. This skill defines how one orchestrator session cuts an approved plan into phases, writes a self-contained prompt for each, launches or hands them to separate sessions, verifies each result independently, and keeps all state in the repository so work can resume after any interruption.

It sits after Plan in the SDD lifecycle (`docs/sdd.md`): `.agents/skills/planning` decides what to build and in which order; this skill decides how that work is executed across sessions. It does not replace the per-phase skills (implementation, testing, review); each phase prompt names the ones it needs.

## When to Use

- A plan has more work than one session can finish with full verification.
- Work must run in parallel across sessions or agents.
- A project is built in stages over days or weeks, with interruptions.
- Different phases need different tools, permissions or reviewers.
- Remediation or migration programs with ordered waves (see `prompts/remediation/00-run-all.md` for a library example of one prompt per fresh session, in ordered waves, with a report per step).

## Preconditions & Inputs

- An approved plan (`.agents/skills/planning`) with milestones, dependencies and verification commands. Requirements and decisions (`docs/requirements.md`, including its decision log from `.agents/skills/grill-me`) and specifications must exist for the phases that depend on them.
- The project's native verification pipeline (format, lint, typecheck, test, build) discovered by `.agents/skills/project-discovery`, or a phase 0 that creates it.
- Knowledge of which actions require the user: secrets and credentials, deployments, payments, data migrations or deletions, external publication, account creation.
- A version-controlled working tree. The orchestrator must be able to read every file a phase produces.

## Discovery Phase

1. **Read the repository state, not the conversation**: Open `docs/plans/PLAN.md` and every `docs/phases/*/` folder that exists. The phase table and the handoff files are the source of truth for what is done.
2. **Map file ownership**: For each planned phase, list the files or directories it will write. Overlapping write sets mean the phases must run sequentially or be re-cut.
3. **Map dependencies**: For each phase, list the phases whose outputs it reads. A phase may start only when all of them are closed.
4. **Find stop points**: Mark every step that needs a secret, a deployment, an irreversible action, a paid resource or a decision not yet in the decision log.
5. **Check the verification baseline**: Run the project's verification pipeline once and record its result, so later failures can be attributed to a phase and not to pre-existing breakage.

## Workflow & Method

```mermaid
flowchart TD
    A["Approved plan"] --> B["Cut into phases: one session each"]
    B --> C["Dependencies + write sets + stop points"]
    C --> D["Write docs/plans/PLAN.md phase table"]
    D --> E["Write phase prompt.md (self-contained)"]
    E --> F["Phase session executes, writes handoff.md + validation-report.md"]
    F --> G["Orchestrator verifies independently"]
    G -- "fails" --> H["Reopen: corrective prompt to same phase"]
    H --> F
    G -- "passes" --> I["Close phase in PLAN.md"]
    I --> J{"Next phase ready? (deps closed, no stop point pending)"}
    J -- "stop point" --> K["Ask the user, record the answer"]
    K --> J
    J -- "yes" --> E
    J -- "all closed" --> L["Final integration verification"]
```

1. **Cut phases**: One phase = one session = one coherent outcome that can be verified on its own (for example "data model and migrations", "authentication", "ordering flow API"). A phase must fit in one session with room for verification; split any phase that does not.
2. **Declare dependencies and write sets**: In the phase table, give each phase its ID (`NN`, zero-padded, never renumbered), name, depends-on list, write set (paths or globs) and stop points.
3. **Single writer rule**: At any time, each file set has at most one writing session. Phases with overlapping write sets never run in parallel. Read-only sessions (review, audit) may run alongside a writer only if they do not edit.
4. **Write the phase prompt** (`docs/phases/NN-<name>/prompt.md`). It must be self-contained, because the executing session has no memory of the orchestrator's conversation. It contains:
   * goal and definition of done (observable, checkable);
   * context to read first: exact file paths (requirements, decisions, specification, previous handoffs), never "as discussed";
   * the skills to read for this phase;
   * the write set: files it may create or modify, and files it must not touch;
   * the verification commands to run and paste;
   * stop points: actions it must not perform and must instead report as pending for the user;
   * the required outputs: `handoff.md` and `validation-report.md` in the phase folder;
   * the commit and branch convention for the project (or "do not commit" when the orchestrator owns commits).
5. **Launch**: Start the phase in a fresh session (or hand the prompt to a person or another agent). Pass the prompt file itself, not a paraphrase.
6. **Phase outputs** (written by the executing session):
   * `handoff.md`: what was done, files changed, decisions taken inside the phase (and any proposed for the decision log), deviations from the prompt, known limitations, pending user actions, and what the next phase needs to know.
   * `validation-report.md`: every verification command run, with its real output excerpt, exit code and test counts as printed (`templates/validation-report.md`). Skipped stages are listed with the reason.
7. **Verify independently**: The orchestrator does not accept the report as proof. It re-runs the verification commands itself, inspects the diff against the write set, checks the definition of done item by item, and confirms that tests fail without the change where the project requires fail-to-pass evidence (`.agents/skills/test-integrity`). Any mismatch reopens the phase with a corrective prompt in the same folder (`prompt-fix-1.md`, ...), never a silent fix by the orchestrator in another phase's files.
8. **Close the phase**: Mark it closed in `docs/plans/PLAN.md` with the date and a pointer to the validation report. Before closing, the phase's security controls and state transitions are checked with targeted mutations (`hardening-baseline` SEC-00.4 and SEC-00.5). Only closed phases unblock dependents.
9. **Stop points**: Before any phase step that needs a secret, a deployment, an irreversible or paid action, or an unrecorded decision, stop and ask the user. Record the answer (decision log or the phase handoff) before continuing. A phase prompt never authorizes these on the user's behalf.
10. **Resume**: After any interruption, the orchestrator rebuilds state only from `docs/plans/PLAN.md`, the phase folders and the repository (diff, branches, test results). If the table and the repository disagree, the repository wins and the table is corrected with a note.
11. **Integrate**: After the last phase, run the full verification pipeline on the integrated result and record it in the plan.

### Multi-agent orchestration (several agent CLIs)

When phases are executed by different agents (for example one agent for backend and logic, another for visual work, the orchestrator auditing), these rules apply on top of the workflow:

1. **Assign by specialty, record it**: The phase table names the executor of each phase, with its model and reasoning effort. A change of executor or effort is a recorded decision, not a silent swap.
2. **Base commit before the first phase**: Auditing a write set needs a diff. Before phase 1, make one local base commit, after excluding reference material and generated output from version control. Then `git diff --name-only <base>` plus untracked files is the real list of files a phase touched. Without that commit, change-scoped audits treat the whole repository as changed. Reference material (example sites, campaign code, vendor samples) goes into `.gitignore` before that commit: otherwise change-scoped audits keep flagging it as product code.
3. **Contracts before parallel work**: When a backend phase and a visual phase must meet (template variables, routes, events, JSON shapes), the orchestrator writes the contract file first. Both phases read it, and neither changes it without reopening.
4. **The orchestrator prepares shared inputs**: Downloads (vendored libraries, fonts, logos, screenshots), each approved by the user, plus specifications, briefs and test fixtures are prepared before the phase that needs them. Their source, license and hash are recorded. Executing agents get a closed list of what they may download, or none.
5. **Approval gate before expensive visual work**: For heavy creative work (generated imagery, a cinematic page), run a cheap first pass: a storyboard or contact sheet plus one prototype, then stop for the user's approval. The user's corrections are recorded verbatim, and only the affected parts are redone.
6. **Quota and rate limits**: When an agent stops on a usage limit, do not retry in a loop. Record in memory and the handoff what was pending and the reset time the tool reported. Continue with independent work, then retry once after that time. If the limit hits again in the next window, move the work to another executor with the orchestrator's review, and record the move. A partial result from a cut-off session is inspected before it is resumed, because it may not compile.
7. **Resume the same conversation**: When the agent CLI supports it, resume the interrupted conversation (by its id) instead of starting fresh, so context is not paid twice.
8. **Unattended permissions are the user's choice**: The permission level agents run with (sandboxed, or without confirmations) is decided by the user once and recorded. Phase prompts still list stop points, because a missing confirmation prompt does not mean authorization.
9. **Ask in rounds**: Collect the user's decisions in short rounds of closed questions with a recommended option, and record every answer in the decision log before writing the phase prompt. If an answer is ambiguous or a question was skipped, ask again. Do not assume.
10. **Heavy generated artifacts**: Large source images, storyboards and capture sets are kept out of version control (or behind an explicit decision), and the phase records their path and size.
11. **Promote what passed a gate**: Lessons from a project are promoted to shared skills only after they have passed a phase gate, in stages, never from plans alone.
12. **Recorded autonomy mode**: When the user authorizes the orchestrator to run phases end to end without asking ("no confirmation cards"), the authorization is written to project memory with its date and scope. It covers launching sessions and agents, verification and one commit per phase. It never covers the stop points (secrets, deployments, prices, legal text, pushes, deletions, account creation), which still wait for the user.
13. **Shared files in order**: When two phases must edit the same file, the second starts its edits only after the first is committed, and uses that committed version as its reference. The order and the shared file are written in both prompts.
14. **Heavy verification belongs to the orchestrator**: Phase sessions do not launch long jobs (whole-suite mutation runs, benchmarks, image rebuilds). They list them in the validation report, and the orchestrator runs them in series inside the machine budget (`.agents/skills/machine-budget`).
15. **Own visual gate**: A visual phase closes only after the orchestrator's own checks, never on the agent's screenshots alone: a scroll-overlap audit at 360, 390, 414 and 1440 px in every theme (`.agents/skills/ui-ux-core/scripts/scroll-overlap-audit.mjs`) and a review of the full contact sheet.
16. **Session continuity**: Before a session ends or the context is about to be lost, the handoff is updated (state, sessions in flight with their ids, next step, open risks), helper scripts move out of temporary folders into a durable ignored folder (`.agents/local/scripts/`), and a short start prompt for the next session is given to the user. Completion notices of sub-sessions reach only the session that started them, so a new orchestrator asks each running session to report to it.
17. **Agent CLI quirks are written down**: Flags that conflict, commands that hang, how each CLI reports a quota stop and how to resume by id are kept in `agent-clis.md` beside this skill, and checked before each launch.
18. **Safety blocks stand**: When a permission rule, hook or safety check blocks an action (a deletion, a command), the orchestrator does not look for another way to do it. It reports the block and lets the user decide.
19. **Launch on the user's turn**: Some agent apps start a session only on a turn that the user's own message began. When the next phase is ready and the current turn was started by a notice, prepare the launch (brief, name, model, effort, working tree) in the handoff, ask the user in one line, and launch on their reply. Sub-session notices arrive truncated (a few thousand characters): the full result is read from the phase's handoff and validation report, never from the notice.
20. **Verify what the agent could not**: When a phase agent reports that it could not run a check (no RAM, a sandbox, a missing browser), the orchestrator runs it in the isolated worktree before closing; screenshots the agent labels as previews or mockups are not evidence. Pages behind a login are audited with a real session (`--cookie` or `AUDIT_COOKIE` in `scroll-overlap-audit.mjs`), seeded with local test data, never with production accounts.
21. **Release-only gates belong to the orchestrator**: Performance tests marked ignored, benchmarks and image rebuilds are run by the orchestrator after the functional checks pass, in the configuration of TST-01.22 and OPS-06.12. A failing gate goes back to the session that has the context, with the measured numbers and the constraints (no lowered threshold, no new dependency).
22. **Ship the verification scripts**: Use `.agents/audit/verify-phase.sh` (isolated worktree, formatting, lint, tests, fail-to-pass and a migration-edit check), `.agents/audit/mutate-switch.py` (Rust: every mutant of the phase diff in one build) and `.agents/audit/mutate-batch.py` (targeted mutations with the failing test's name, base green before and after) instead of rewriting them per session; project-specific copies live in `.agents/local/scripts/` and the handoff names them.
23. **Self-scan before a gate**: When the product ships a scanner or rule catalog, the phase gate runs it against the product's own pages (TST-02.19); a finding on our own wording is triaged as a possible false positive before it is accepted as a defect.

## Outputs & Artifacts

- **`docs/plans/PLAN.md`**: the phase table and orchestration state:

  | Phase | Name | Depends on | Write set | Stop points | Status | Validation |
  |---|---|---|---|---|---|---|

  Status is one of `pending`, `ready`, `running`, `verifying`, `reopened`, `blocked-user`, `closed`. Plus the verification baseline, the list of pending user actions, and the final integration result.
- **`docs/phases/NN-<name>/prompt.md`**: the self-contained phase prompt (plus `prompt-fix-N.md` for reopenings).
- **`docs/phases/NN-<name>/handoff.md`**: the phase's handoff to the orchestrator and to later phases.
- **`docs/phases/NN-<name>/validation-report.md`**: real verification evidence from the phase session, followed by the orchestrator's independent verification result.

## Safe Actions & Guardrails

- **One phase, one session**: Do not chain several phases inside one executing session; the boundary is what keeps each verifiable.
- **Commit and prove every phase**: Phased work starts from a base commit, made before phase 1 (multi-agent rule 2), and every phase closes with its own commit and a fail-to-pass proof (`red-green.sh --base <previous phase commit>`) before the next phase starts. Building several phases in a row with no commits and no fail-to-pass runs, and testing them all at the end, is not allowed: the per-phase proof cannot be recovered afterwards. This applies whether the phases are run by one agent or by many, and whatever the size of the project.
- **One writer per file set**: Never run two writing sessions over overlapping paths, even briefly.
- **Self-contained prompts only**: A prompt that depends on the orchestrator's conversation ("continue as we said") is invalid.
- **Repository over memory**: State that is not written in the repository does not exist for resumption.
- **The user owns stop points**: Secrets, deployments, production data changes, deletions, payments, publication and account creation always wait for the user's explicit answer in that moment. Approval for one stop point does not extend to the next.
- **Secrets never enter prompts, handoffs or reports**: Refer to the secret by name and to where it is configured, never its value.
- **No self-certification**: A phase is not closed on its own report; the orchestrator's independent verification is required.
- **Do not edit closed phases from a later phase silently**: If a later phase must change an earlier phase's files, it is declared in its write set and noted in its handoff.

## Validation & Verification

- `docs/plans/PLAN.md` has no dependency cycles, and no two phases that can run at the same time have overlapping write sets.
- Every phase folder contains `prompt.md`, `handoff.md` and `validation-report.md` before the phase is marked closed.
- Every closed phase has the orchestrator's independent verification recorded, with commands and real exit codes.
- `git log` shows the base commit and then one commit per closed phase, and each phase's validation report records a `red-green.sh` PASS against the previous phase's commit.
- Every stop point has a recorded user answer before the action it guarded was taken.
- A fresh session given only the repository can state which phase is next and why.

## Failure Handling & Rollback

- **Phase verification fails**: Set the phase to `reopened`, write a corrective prompt with the failing evidence, and re-run it in a session. Do not start dependents.
- **A phase wrote outside its write set**: Reject the phase, revert only those out-of-scope edits after inspecting the diff (never discard unrelated user work), and reopen with a stricter prompt.
- **Two sessions collided on the same files**: Stop both, keep the repository state, reconcile by hand against both handoffs, and re-cut the write sets before resuming.
- **Plan proves wrong mid-flight**: Pause dependents, update the plan through `.agents/skills/planning`, add or re-cut phases with new IDs (never renumber), and note the change in `docs/plans/PLAN.md`.
- **A stop point cannot be answered** (user unavailable, third-party input missing): Mark the phase `blocked-user`, continue only with independent phases, and list the pending item in the plan.

## Success Criteria

- Every phase closed with independent, reproducible evidence.
- No lost or overwritten work between sessions.
- Any session, human or agent, can resume from the repository alone.
- No secret, deployment or irreversible action happened without the user's explicit answer at that moment.
- The integrated result passes the full verification pipeline.

## Anti-Patterns & Traps

- **Orchestrator-as-implementer**: The orchestrator fixing phase code itself, which bypasses the phase's prompt, handoff and verification.
- **Trusting the report**: Closing phases on the executing session's claim without re-running verification.
- **Conversation-memory state**: Tracking progress in chat instead of `docs/plans/PLAN.md`.
- **Mega-phases**: Phases too big to verify in one session, which reintroduces the problem this skill solves.
- **Parallel writers**: Running two sessions over the same module "because they touch different functions".
- **Implicit context**: Prompts that say "use the approach from before" instead of citing files.
- **Blanket authorization**: A phase prompt that pre-approves deployments or secret handling.
- **Renumbering phases**: Breaking references in handoffs, commits and decision logs.

## Lightweight Variant

For a plan of two or three short phases:
- Keep the phase table as a section of the implementation plan instead of a separate `docs/plans/PLAN.md`.
- Use one file per phase (`docs/phases/NN-<name>.md`) holding prompt, handoff and validation sections.
- The single writer rule, independent verification and user stop points still apply in full.
