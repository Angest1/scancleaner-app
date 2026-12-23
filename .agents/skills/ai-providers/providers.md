# AI Provider Access Surfaces (reference, verified October 2026)

A decision aid, not legal advice. Provider terms, tiers and prices change: confirm each row against the provider's current documentation before relying on it, and record the date in `docs/ai/providers.md`.

| Surface | Identity | Training on your data | Retention and zero data retention | Residency |
|---|---|---|---|---|
| Gemini API with a free-tier key (AI Studio) | API key | Inputs and outputs may be used to improve Google products outside the EEA, UK and Switzerland | Limited retention; not for customer data | Global infrastructure, no region pinning |
| Gemini API with a billed key | API key from a project with Cloud Billing | Not used for training | Abuse-monitoring retention; a zero data retention option exists with conditions (no caching, file persistence or grounding features that store data) | Check the current terms |
| Vertex AI (Gemini and other models) | IAM, service accounts, workload identity | Customer data is not used to train Google models without permission | In-memory caching on by default (can be disabled); abuse-monitoring prompt logging can be excepted for zero data retention | Regional endpoints and data residency options; enterprise controls such as customer-managed keys and perimeter controls (confirm per model and region) |
| OpenAI API | Project API keys, admin keys | Not used for training by default | Abuse-monitoring logs kept for a limited period; Zero Data Retention or Modified Abuse Monitoring by approval at organization or project level; Responses API application state kept 30 days by default | Data residency options for eligible projects (confirm) |
| Anthropic API | API keys, workspaces | Not used for training by default (confirm current terms) | Limited retention for safety monitoring; zero retention by agreement | Confirm current regional options |
| Hosted third-party models on a cloud (Vertex Model Garden, Amazon Bedrock, Azure) | Cloud IAM | Provider and cloud terms both apply | Cloud retention modes plus the model owner's terms (Bedrock documents retention modes for hosted OpenAI models) | Cloud region controls |

Selection checklist: data classes sent, minors involved, residency required, zero retention required, language quality measured on your evaluation set, cost per request at expected volume, outage and deprecation policy, DPA and sub-processor list, exit plan (second provider and prompt portability).

Multilingual notes: evaluate on your languages and variants, not on benchmarks alone; compare at least two candidate models on a native-speaker evaluation set; evaluate cross-lingual retrieval before choosing an embedding model; keep fixed legal and consent text human-translated.
