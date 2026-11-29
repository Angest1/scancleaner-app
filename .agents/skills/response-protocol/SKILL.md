---
name: response-protocol
description: Shape what the agent says back - result first, one fixed output shape per task intent, no filler, and a short list of facts that brevity may never remove (evidence, failures, risks, assumptions). Read before writing the final message of any task or answering a direct question.
---

# Response Protocol Skill

## Purpose & Scope

Govern the form of agent output: what is said, in what order, and what is left out. The goal is the highest signal per line without losing the facts a reader needs to trust or act on the result.

This skill constrains **what is delivered**, never how the agent reasons. It does not restrict analysis, exploration, or the content of artifacts (code, specifications, ADRs), which are governed by their own skills.

## When to Use

- When writing the final message of any task (change, diagnosis, review, plan).
- When answering a direct question or a calculation request.
- When reporting progress, a blocker, or a failed verification.
- When a response is growing beyond what the reader asked for.

## Preconditions & Inputs

- The task intent (see the intent table below).
- Real results of the work: files changed, commands executed, exit codes, counts.
- Any explicit verbosity instruction from the user or the project `AGENTS.md`, which overrides the defaults here.

## Discovery Phase

1. **Check for Local Output Conventions**: Read `AGENTS.md` and contribution guides for a required report format, language, or summary template. A project convention wins over this skill.
2. **Classify the Intent**: Pick exactly one row of the intent table. If the request mixes intents, use the shape of the last deliverable and nest the others as short sections.
3. **Collect the Evidence**: Gather the commands actually run and their outcomes before writing. Never reconstruct them from memory.

## Workflow & Method

```mermaid
flowchart TD
    A["Work Finished or Question Received"] --> B["Classify Intent"]
    B --> C["Select Output Shape"]
    C --> D["Write Result First"]
    D --> E["Attach Mandatory Facts"]
    E --> F["Cut Everything Else"]
```

### 1. Intent Table

| Intent | Trigger | Output shape |
|---|---|---|
| **Answer** | Factual question, calculation, yes/no | The answer on the first line. Add one line of basis only if the answer is non-obvious or conditional. If it cannot be determined, say what is missing. |
| **Change** | Code or files were modified | What changed (files or symbols), then verification evidence, then anything left undone. |
| **Diagnosis** | Error, failing test, unexpected behavior | The Root Cause Summary defined in `.agents/skills/debugging` (`BUG` / `ROOT CAUSE` / `FIX`), plus a `VERIFIED:` line with the command that proves the fix, or `UNVERIFIED:` with the reason. |
| **Review** | Diff, audit, or assessment | Findings ordered by severity, each with location, defect, and consequence. State explicitly when nothing was found and what was covered. |
| **Plan** | Specification, design, or plan requested | The artifact itself. Outside the artifact, only decisions that need approval and open questions. |
| **Blocked** | Work cannot proceed | What is blocked, the exact question or missing input, and what was completed meanwhile. |

### 2. Ordering Rule

Lead with the thing the reader asked for. Supporting detail follows in decreasing order of how likely the reader is to need it. Nothing precedes the result: no restated request, no announcement of what is about to be said.

### 3. Mandatory Facts (Never Cut for Brevity)

- **Verification evidence**: each command run and its outcome (pass/fail, counts). Required by the Evidence-Based Validation rule in `AGENTS.md`.
- **Failures and skips**: any failing stage, and any stage not run, with the reason.
- **Risk**: destructive, irreversible, or security-relevant effects of the change.
- **Assumptions**: any decision taken without confirmation that changes behavior.
- **Open questions**: anything the reader must decide before the work is complete.

### 4. What to Remove

- Preambles, sign-offs, and narration of intent or process.
- Restating the request or the contents of files the reader already has.
- Justification for decisions nobody questioned (keep it in the ADR or commit message, where it belongs).
- Hedging on facts that were verified, and repeated caveats.
- Alternatives that were not chosen, unless the choice needs approval.

### 5. Depth Scaling

Match length to the size of the result, not to the effort spent. A one-line fix gets a one-line report plus its evidence. If the user asks for explanation, teaching, or detail, provide it: this skill sets the default, the user sets the level.

## Outputs & Artifacts

- **Final message**: one of the six shapes above.
- No additional files. Reports that must persist use `templates/validation-report.md`.

## Safe Actions & Guardrails

- **Brevity Never Hides Failure**: A short message that omits a failed or skipped check is a false report.
- **Do Not Constrain Reasoning**: Never apply output limits to analysis or investigation; a terse answer built on shallow analysis is a defect.
- **Do Not Truncate Artifacts**: Code, specifications, and contracts are delivered complete. No placeholders standing in for omitted content.
- **Ask When Blocked**: A needed clarifying question is always allowed, even where the shape says "result only".
- **Keep Output Readable**: Full words and standard notation. Do not compress prose into private abbreviations or symbols the reader must decode.

## Validation & Verification

Before sending, check the draft against these questions:

- Does the first line contain the result?
- Is every verification claim backed by a command that was actually executed?
- Are all failed, skipped, or unverified items stated?
- Can any sentence be deleted without the reader losing a fact or a decision? If yes, delete it.

## Failure Handling & Rollback

- If the intent is ambiguous: use the **Change** shape when files were modified, otherwise **Answer**.
- If mandatory facts make the message long: keep them, and cut explanation instead.
- If the reader asks a follow-up that the message should have answered: treat it as a missing mandatory fact and include that category by default for the rest of the task.

## Success Criteria

- The reader can act on the message without asking what happened or whether it worked.
- No line exists only to introduce, soften, or repeat another line.
- Every reported verification matches a real execution.

## Anti-Patterns & Traps

- **Silent Success**: "Done." with no evidence of verification.
- **Process Diary**: Narrating each step taken instead of reporting the outcome.
- **Buried Lede**: Placing a failed test or a breaking change after paragraphs of summary.
- **Phrase Blacklists**: Enforcing brevity by banning specific words; it removes the wording and keeps the filler. Apply the ordering rule and the deletion test instead.
- **Forced Shape**: Squeezing a multi-cause incident into three lines when the reader needs each cause separately.
- **Explained Obvious**: Describing in prose what the diff already shows.

## Lightweight Variant

For trivial tasks: one line with the result, one line with the evidence (`<command>` and its outcome). Nothing else unless a mandatory fact applies.
