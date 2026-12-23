---
name: ai-providers
description: Router and core rules for using LLM providers in products - choosing the access surface and tier (Gemini API versus Vertex AI, OpenAI API, others), no-training and retention settings, data minimization, server-side keys and least-privilege identities, regional residency, cost and abuse caps, model version pinning, multilingual model selection, structured output validation, observability and evals. Read before adding an AI provider, an API key, a model call, an embedding pipeline or changing a model.
metadata:
  kind: guardrail
  role: router
  pack: integrations
---

# AI Providers Guardrail

## Purpose & Scope

An LLM call sends your users' data to another company, costs money per token and returns untrusted text. This skill sets the controls for choosing and operating providers; conversation behavior and safety are owned by `ai-chatbots`. A comparison of access surfaces with verified facts and dates is in `providers.md` in this folder.

Verified facts (October 2026; re-check, terms change): the Gemini API free tier uses submitted content to improve Google products outside the EEA, UK and Switzerland, while a key tied to a billed account and Vertex AI do not train on customer data; Vertex AI caches Gemini inputs in memory by default (it can be disabled) and may log prompts for abuse monitoring unless an exception is approved; OpenAI does not train on API data by default, keeps abuse-monitoring logs for a limited period unless Zero Data Retention or Modified Abuse Monitoring is approved (organization or project level), and the Responses API keeps application state for 30 days by default. EU AI Act Article 50(1), telling people they are interacting with an AI system, applies from 2026-08-02.

## Applies When

Any call to an LLM, embedding, speech or image-generation API; any API key for such a provider; any change of model, region or provider.

## Controls

| ID | Rule | Sev |
|---|---|---|
| AI-01.1 | `docs/ai/providers.md` records each use case with the data classes sent, provider and access surface, model, region, retention and training posture, contract and DPA, sub-processors and owner; reviewed quarterly | H |
| AI-01.2 | Production traffic uses a surface and tier with a no-training commitment (Vertex AI, a billed Gemini API key, the OpenAI API under its API terms, or equivalent); free tiers, consumer apps and playgrounds never receive customer data | C |
| AI-01.3 | Retention is chosen deliberately: Vertex in-memory caching and abuse-monitoring logging settings, OpenAI Zero Data Retention or Modified Abuse Monitoring where approved, and stateful features (stored responses, files, caches, threads) avoided or time-boxed when zero retention is required | H |
| AI-01.4 | Data is minimized before sending: no credentials, secrets or special-category data; PII redacted or pseudonymized unless the purpose requires it; minors' data follows `age-gate`; a policy blocks what must never leave | H |
| AI-01.5 | Provider keys are server-side only, per environment and per project, with provider spend limits; Google workloads prefer service accounts or workload identity with least-privilege roles over long-lived keys; keys are rotated and covered by secret scanning; browser-side use of provider SDKs is forbidden | C |
| AI-01.6 | Region and endpoint are chosen to satisfy residency (regional endpoints rather than global where required); cross-border transfers are documented in the privacy program | H |
| AI-01.7 | Cost and abuse controls exist: per-tenant and per-user quotas, maximum input and output tokens, timeouts, concurrency caps, budget alerts with hard caps, and rate limits on every endpoint that triggers a model call (`rate-limiting`) | H |
| AI-01.8 | Model identifiers are pinned and deprecation dates tracked; upgrades pass the evaluation suite; a tested fallback model or provider and a kill switch exist | H |
| AI-01.9 | Multilingual quality is measured, not assumed: the models are evaluated per target language (for example Spanish with regional variants, Portuguese, English) on realistic inputs including code-switching, diacritics, dates, currencies and numerals; multilingual embeddings are evaluated for cross-lingual retrieval; legal and consent text is translated by humans | M |
| AI-01.10 | Model output is untrusted: structured outputs or tool schemas are validated before use, refusals, truncation, empty and malformed outputs are handled, and output is encoded for its destination | H |
| AI-01.11 | Observability records request id, model and version, token counts, latency, cost and safety blocks per call; raw prompts and outputs are logged only when needed, redacted and kept briefly (`logging-audit`) | M |
| AI-01.12 | Contractual and regulatory duties are mapped: DPA with each provider, sub-processors in the privacy policy, EU AI Act transparency (Article 50) and automated-decision rules of the target countries; no solely automated decision with legal or similarly significant effect without human review | H |
| AI-01.13 | Prompts and templates are versioned in the repository, reviewed like code, contain no secrets, and every change runs the evaluation suite | M |
| AI-01.14 | Provider outages degrade gracefully: retries with jitter, circuit breaker, queueing or a clear fallback message, and status monitoring | M |
| AI-01.15 | Provider safety settings and moderation are configured for the use case and are not disabled without a recorded risk decision | M |
| AI-01.16 | An evaluation set per language and use case runs in CI or on a schedule with pass thresholds; unit tests use deterministic fakes of the model client and never assert on live model output (`test-integrity`) | H |

Skill index:

| Skill | Owns |
|---|---|
| `ai-chatbots` | conversation scope, disclosure, prompt injection, tool permissions, RAG isolation, handoff, evaluation, channel rules |

## Detection

- `bash .agents/audit/scan.sh ai` finds provider usage, keys, browser-side calls, floating model aliases, missing token limits, user input interpolated into system prompts, model-controlled code execution and prompt logging.
- Inspect provider consoles: billing tier, project keys, spend limits, data retention settings, regions, members.
- Review one real request end to end: what data leaves, to which endpoint, with what identity.

## Fix Recipes

- Gemini through Vertex AI: use the regional endpoint, a service account with the minimal Vertex role, application default credentials or workload identity instead of API keys; disable caching and request the abuse-monitoring exception when zero data retention is required.
- Gemini API key path: use a key from a project with Cloud Billing linked, store it server-side, restrict it by API, and treat the free tier as development only.
- OpenAI: one project per environment with its own key and spend limit; set data retention controls at project level when approved; set `store: false` (or the equivalent) when stateful storage is not needed.
- Gateway: a single internal `LlmClient` that owns timeouts, retries, token caps, model ids, redaction, cost metering and logging, so no feature calls a provider SDK directly.
- Multilingual: keep an evaluation set per language with expected answers written by native speakers; compare models on it before choosing; keep language detection and an explicit fallback; use multilingual embedding models only after a cross-lingual retrieval test.
- Structured output: ask for a JSON schema or use tool-calling, then validate with the project's schema library and reject or repair invalid output.

## Verification

- A request from the staging app shows the expected model, region and no-training setting in the provider console.
- Keys do not appear in the repository, bundles or logs (`scan.sh secrets`, `scan.sh ai`).
- A load test hits quotas and caps without runaway cost; the budget alert fires.
- The evaluation suite passes per language; switching to the fallback model keeps the suite above threshold.

## Anti-Patterns & Traps

- A prototype running on a free-tier key and shipping to production.
- `NEXT_PUBLIC_OPENAI_API_KEY`, or calling the provider from the browser.
- A floating `latest` alias that changes behavior overnight.
- No token cap on a public endpoint (a cost-amplification attack).
- Treating "supports Spanish" as evidence of quality in your domain and variant.
- Logging full prompts that contain personal data.
- Unit tests that call the real model and assert on today's answer.

## Remediation Prompt

`prompts/remediation/37-ai-providers.md`
