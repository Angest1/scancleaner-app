---
name: grill-me
description: Interrogate the user in structured rounds of closed questions, each with options and one marked recommendation, until no assumption that changes scope, data model, security or cost remains; record every answer as a decision with its discarded alternative, separate user decisions from declared technical defaults, and list the data a third party must supply. Read before fixing requirements or whenever a plan rests on unconfirmed assumptions.
---

# Grill-Me Skill

## Purpose & Scope

Replace assumptions with recorded decisions. Agents tend to fill gaps with plausible guesses, and a guess about scope, data, security or cost becomes an expensive rewrite later. This skill runs a disciplined interrogation: closed questions grouped by topic, each with options and a recommendation, asked in rounds until nothing material is assumed. Every answer is written down as a decision together with the alternative it discarded.

It also draws a hard line between two kinds of gaps:
- **User decisions**: choices with business, legal, cost or experience consequences. Only the user may make them.
- **Technical defaults**: conventional engineering choices with no material consequence for the user. They are declared, not asked, and the user may override them.

It sits between `.agents/skills/brainstorming` (which produces the open questions) and `.agents/skills/requirements` (which turns decisions into requirements). It can be re-run at any later stage when a new assumption surfaces.

## When to Use

- After a brainstorm, to close its Open list.
- Before writing requirements for a new product or a major feature.
- When a plan, specification or phase prompt contains words like "probably", "assume", "for now" or "TBD".
- When the user says "ask me everything you need" or "grill me".
- Before an irreversible or costly step whose inputs were never confirmed.

## Preconditions & Inputs

- The request, and `docs/brainstorm.md` when it exists.
- Existing `docs/requirements.md` and its decision log, so settled questions are not asked again.
- Project context (`.agents/skills/project-discovery`) when a repository exists: questions the code or configuration already answers must not be asked.
- A way to ask the user closed questions (chat, a question tool, or a written questionnaire). If the user is not reachable, the skill stops at the list of pending questions; it never answers on the user's behalf.

## Discovery Phase

1. **Inventory assumptions**: Read the inputs and list every statement that is not confirmed by the user, the code or a cited constraint.
2. **Classify each gap** with the materiality test. A gap is a **user decision** if any answer would change at least one of:
   * **Scope**: what is built, for whom, in which release.
   * **Data model**: what is stored, its ownership, identity, retention, relationships or multi-tenancy.
   * **Security and privacy**: who can see or do what, authentication, personal or sensitive data, regulated data, audit duties.
   * **Cost**: money, vendor lock-in, running cost, licences, or significant delivery time.
   * **User-visible behavior** that the user would reasonably expect to choose (wording, flows, pricing, notifications).
   Otherwise it is a **technical default** (naming, folder layout, formatting, a conventional library within the chosen stack, retry counts within normal ranges). When unsure, treat it as a user decision.
3. **Mark third-party inputs**: Facts only someone other than the user can supply (credentials, legal entity details, tax identifiers, vendor account settings, brand assets, existing data exports, counsel review). These are not asked as decisions; they are listed as pending deliveries.
4. **Remove answered questions**: Drop anything the repository, existing documents or prior decisions already settle; cite the source instead.

## Workflow & Method

```mermaid
flowchart TD
    A["Assumption inventory"] --> B{"Materiality test"}
    B -- "User decision" --> C["Question backlog grouped by topic"]
    B -- "Technical default" --> D["Declared defaults list"]
    B -- "Third-party fact" --> E["Pending third-party inputs"]
    C --> F["Round: ask 3-7 closed questions on one topic"]
    F --> G["Record each answer as a decision + discarded alternative"]
    G --> H{"New assumptions surfaced?"}
    H -- "yes" --> B
    H -- "no, backlog empty" --> I["Present defaults for override & close"]
```

1. **Group by topic and order by impact**: Typical topics are actors and roles, scope and releases, data and ownership, security and access, money and billing, integrations, operations and support, legal and markets. Ask the topics whose answers constrain others first (scope and data before screens).
2. **Write closed questions**: Each question has
   * one decision to make, phrased so it can be answered by choosing,
   * 2 to 4 mutually exclusive options, each with its consequence in one line,
   * exactly one option marked as recommended, with a one-line reason,
   * an implicit "other" answer the user can always give.
   Never ask open essays ("how should payments work?"); never bundle two decisions in one question.
3. **Ask in rounds**: One topic per round, 3 to 7 questions per round. Wait for the answers before the next round, because answers change later questions.
4. **Record every answer immediately** as a decision entry: ID, topic, question, chosen option, discarded alternative(s), reason given (or "user preference"), date, decided by. A recommended option that the user accepts is still recorded as the user's decision.
5. **Re-run the materiality test** after each round: answers often create new gaps (choosing invoices raises tax data; choosing multi-branch raises tenancy). Add them to the backlog.
6. **Declare technical defaults**: Present the defaults list once, compactly, as "will apply unless you object". Silence keeps the default; an objection turns that item into a user decision and it is asked as a question.
7. **Close**: The interrogation ends when the backlog is empty, i.e. every material gap is a recorded decision, and only technical defaults and third-party inputs remain. State this explicitly and list the pending third-party inputs with who must supply each one and which phase needs it.

## Outputs & Artifacts

- **Decision log inside `docs/requirements.md`** (a `## Decision Log` section; create it from `templates/requirements.md` if the file does not exist yet):

  | ID | Topic | Decision | Discarded alternative | Reason | Decided by | Date |
  |---|---|---|---|---|---|---|

  Use stable IDs (`D-001`, `D-002`, ...); never renumber. A changed decision gets a new ID that names the one it supersedes.
- **Technical defaults** (a `## Technical Defaults` section): each default with a one-line rationale, marked "declared, not asked".
- **Pending third-party inputs** (a `## Pending Third-Party Inputs` section): item, who supplies it, needed by (phase or milestone), status.
- **Open questions**: only if the session stopped early; each with its options and recommendation so the next session can resume.

## Safe Actions & Guardrails

- **Never assume a material answer**: If a gap passes the materiality test, it is asked, even if the recommendation seems obvious.
- **Never answer for the user**: An unreachable user leaves questions open; they are not converted into defaults.
- **One decision per question, one recommendation per question**: Mark it clearly; the user must be able to accept it with one word.
- **Do not ask what the repository answers**: Cite the file instead. Asking known facts erodes trust and wastes rounds.
- **Do not hide decisions inside defaults**: A default that affects cost, data, security or scope is a mislabeled decision.
- **Secrets are never collected in chat**: Credentials and keys are third-party inputs delivered through the project's secret mechanism, not answers in the decision log.
- **Respect fatigue**: Keep rounds short; stop and save progress if the user asks to pause.

## Validation & Verification

- Every assumption from the inventory ends in exactly one place: the decision log, the technical defaults, the third-party inputs, or a cited source.
- Every decision entry has a discarded alternative (or "none offered" with the reason) and who decided.
- No entry in Technical Defaults would change scope, data model, security or cost (re-apply the materiality test to the list).
- No question remains open, or the session explicitly reports which are open and why.
- A reviewer reading only `docs/requirements.md` can tell what was decided, by whom, and what was rejected.

## Failure Handling & Rollback

- **The user answers "you decide"**: Apply the recommended option, record it with "Decided by: user delegated to recommendation", and keep it visible for later review. Do this only for the question asked, never as a blanket rule.
- **Contradictory answers**: Stop the round, show both decisions side by side, and ask one question that resolves the conflict. Supersede the losing entry; do not delete it.
- **A later discovery invalidates a decision**: Add a superseding entry with the reason and flag every artifact (requirements, specification, plan) that depends on the old one.
- **The user stops mid-session**: Save the decision log and the remaining backlog in `docs/requirements.md` so the next session resumes from the file, not from memory.

## Success Criteria

- Zero material assumptions remain in the requirements, specification or plan.
- Every decision is traceable to the user, with the alternative it displaced.
- The user spent their attention only on choices that matter; conventional choices were declared, not asked.
- The list of what third parties must deliver, and by when, is complete.

## Anti-Patterns & Traps

- **Open-ended questionnaires**: Long lists of essay questions that push the design work back to the user.
- **Question bundling**: "Do you want roles and audit logs and SSO?" in one question.
- **Missing recommendation**: Options without a marked recommendation force the user to do the analysis.
- **Default laundering**: Labeling a costly or security-relevant choice as a technical default to avoid asking.
- **Over-asking**: Asking about formatting, naming or folder layout, which buries the decisions that matter.
- **Unrecorded answers**: Decisions that live only in the chat transcript are lost when the session ends.
- **Silent supersession**: Changing a decision without a new entry, which breaks traceability.

## Lightweight Variant

For a small feature or a single ambiguity:
- Ask one round of at most three closed questions, each with options and a recommendation.
- Record the answers as decision entries in the feature's requirements note (or the PR description when no requirements file exists), plus a one-line list of declared defaults.
