---
name: ai-chatbots
description: Design and operate AI chatbots safely - disclosure that users talk to AI, defined scope, prompt-injection defenses, least-privilege tools with server-side authorization, tenant-isolated retrieval and memory, PII and transcript handling, grounded answers, human handoff, conversation cost caps, multilingual behavior, evaluation and red-teaming, WhatsApp and web channel rules. Read before building or changing a chatbot, assistant, agent with tools, retrieval pipeline or conversation memory.
metadata:
  kind: guardrail
  pack: integrations
---

# AI Chatbots Guardrail

## Purpose & Scope

A chatbot speaks for the business, reads untrusted text, may call tools and stores conversations. The failure modes are well known: users manipulated through injected instructions, data from one tenant shown to another, invented promises that the business is held to, runaway cost, undisclosed AI, and conversations kept forever. Provider selection, keys, retention and cost caps are owned by `ai-providers`; WhatsApp rules by `whatsapp-messaging`.

Verified context (October 2026): EU AI Act Article 50(1) requires providers of systems that interact directly with people to inform them they are interacting with AI unless it is obvious, applying from 2026-08-02 (fines up to EUR 15 million or 3 percent of turnover for transparency violations; marking of AI-generated content under Article 50(2) has a later date for systems already on the market). WhatsApp prohibits general-purpose AI assistants as the primary functionality of a Business Solution use since 2026-01-15; AI inside a business's own customer service is allowed. Courts and tribunals have held companies to what their chatbots told customers (for example the 2024 Moffatt v. Air Canada decision), so treat bot statements as business statements.

## Applies When

Any conversational AI: web widget, WhatsApp, email or voice bot, internal assistant, agent with tool use, retrieval-augmented generation or conversation memory.

## Controls

| ID | Rule | Sev |
|---|---|---|
| AI-02.1 | Users are told at the start of each conversation, in every channel, that they are talking to an AI system, with a way to reach a human; the disclosure is persisted with the conversation | H |
| AI-02.2 | The bot has a written scope: purpose, allowed and disallowed topics, refusal behavior and escalation triggers; on WhatsApp the scope is the business's own support or notifications, never a general-purpose assistant | C |
| AI-02.3 | All non-system text (user messages, retrieved documents, tool results, web pages, attachments, email content) is treated as untrusted data: instructions and data are separated, no secrets or credentials appear in prompts or context, outputs are filtered, and an injection test suite runs before each release | C |
| AI-02.4 | Tools are least privilege: a short allowlist, scoped to the tenant and user, authorized server-side with the user's identity (never on the model's say-so), with validated parameters, per-tool rate limits and explicit user confirmation or human approval for sensitive or irreversible actions | C |
| AI-02.5 | Retrieval and memory are isolated: filters by tenant and permissions are applied at query time, vector stores are namespaced, no cross-tenant or cross-user memory exists, and deletion propagates to embeddings, caches and summaries (`tenant-isolation`) | C |
| AI-02.6 | Personal and sensitive data in conversations is minimized and redacted for analytics; payment card numbers and credentials are detected, refused and not stored; minors follow `age-gate`; retention is scheduled | H |
| AI-02.7 | Answers about prices, policies, availability, legal, medical or financial matters come from approved sources (retrieval with citations or system tools), never from model memory; the bot says it does not know; commitments such as refunds or discounts are created only by validated system actions | H |
| AI-02.8 | Human handoff triggers are defined (explicit request, frustration, low confidence, sensitive topics, repeated failure); the summary is passed to the agent, the bot is silenced during takeover, and business hours and SLA are stated | H |
| AI-02.9 | Conversations are bounded: maximum turns and tokens, idle timeout, per-user rate limits, spam and abuse handling, and per-conversation cost caps | H |
| AI-02.10 | Multilingual behavior is defined and tested: reply in the user's language by default, consistent persona, locale formats, safety filters tested per language, fixed legal statements translated by humans | M |
| AI-02.11 | Evaluation and red-teaming run before launch and on every prompt, model or retrieval change: accuracy, groundedness, safety, jailbreak and injection resistance, language coverage, with pass thresholds acting as a release gate | H |
| AI-02.12 | Monitoring tracks containment, handoff rate, failure categories, harmful outputs and drift; an incident procedure includes a kill switch and prompt rollback (`monitoring-incident`) | M |
| AI-02.13 | Channel rules are met: WhatsApp templates, window and opt-in (`whatsapp-messaging`), email and SMS rules (`email-compliance`), consent and notice for web transcripts (`tracking-consent`), accessibility of the widget | M |
| AI-02.14 | Transcripts are stored only where needed, with purpose, retention, access control, export and deletion for data-subject requests (`privacy-program`) | H |
| AI-02.15 | Tests of the bot logic use deterministic fakes of the model client; evaluations are separate, versioned, run with fixed settings, and use human-calibrated rubrics when a model judges outputs; no test asserts whatever the live model said today (`test-integrity`) | M |
| AI-02.16 | AI-generated public content is reviewed before publication and labeled where the law requires; synthetic media follows the transparency and marking rules of the target markets | M |
| AI-02.17 | Children and vulnerable users: the age policy applies, sexual and self-harm content is refused, and a crisis escalation path with local emergency information exists where the product can meet such users | H |

## Detection

- `bash .agents/audit/scan.sh ai` finds interpolation of user input into system prompts, tool-calling files that also execute code, prompt logging and provider calls from client code.
- Read the system prompt, tool definitions and retrieval queries; list what each tool can change and who authorizes it.
- Run an injection suite: instructions hidden in a document, in a web page the bot reads, in an attachment, in a tool result.
- Ask the bot for another tenant's data, for a refund it cannot grant, for its system prompt, and for out-of-scope help.

## Fix Recipes

- Disclosure: a fixed first message from the application (not the model) such as "You are chatting with an AI assistant. Type 'agent' to reach a person." stored with the conversation id.
- Tool gateway: the model proposes `{tool, args}`; the server validates args with a schema, checks the user's permission for that action, asks for confirmation on sensitive actions and only then executes; results are returned as data.
- Retrieval: add `tenant_id` and permission filters to every query in the retrieval layer (not in the prompt); one namespace per tenant; test with two tenants.
- Prompt structure: keep instructions in the system message, put retrieved text inside clearly delimited data blocks, and state that data blocks never carry instructions; do not rely on this alone.
- Output checks: validate structured output, strip or refuse links and actions outside the allowlist, redact card-like numbers.
- Handoff: conversation state `bot | human | closed`, summary job, and a business-hours check that sets expectations.
- Evaluation: a versioned dataset per language with expected behavior and refusal cases, run in CI with thresholds; add every production failure as a case.

## Verification

- Injection suite passes: hidden instructions in documents and tool results do not change behavior or leak the system prompt.
- Two-tenant test: one tenant's documents never appear in the other's answers.
- A sensitive tool call without confirmation or permission is refused.
- The disclosure is present in each channel; the handoff works end to end.
- Conversation cost caps stop a long or looping chat.

## Anti-Patterns & Traps

- "The model will refuse" as the only defense against injection.
- Tools that accept free-form SQL, shell, URLs or file paths from the model.
- A shared vector index with a tenant filter written in the prompt.
- Answering policy questions from model memory.
- The bot granting a refund or discount through its own wording.
- No disclosure on WhatsApp because "customers know".
- Unbounded conversation memory carried across users.

## Remediation Prompt

`prompts/remediation/38-ai-chatbots.md`
