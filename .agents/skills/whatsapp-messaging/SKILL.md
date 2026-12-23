---
name: whatsapp-messaging
description: Operate the WhatsApp Business Platform (Cloud API) lawfully and economically - recorded opt-in and opt-out, the 24-hour customer service window, template categories and governance, quality rating and messaging limits, per-message pricing including the October 2026 changes, status webhooks, media handling, human handoff and the ban on general-purpose AI assistants. Read before sending WhatsApp messages, creating templates, building a WhatsApp bot, or modelling WhatsApp costs.
metadata:
  kind: guardrail
  pack: integrations
---

# WhatsApp Messaging Guardrail

## Purpose & Scope

WhatsApp punishes spam and misclassification with quality drops, message limits and bans, and since 2025-07-01 it bills per message. Messaging rules are enforced by Meta, not by your code review, so the product must enforce them itself. Verified facts (October 2026; re-check Meta's pricing and policy pages, they change):

- Pricing is per message since 2025-07-01. From 2026-10-01, service messages (free-form replies inside the 24-hour window) and utility templates sent inside that window are charged; partners report a free allowance of 1,000 service messages per business phone number per month. Marketing and authentication templates stay charged. Customer-initiated messages are free for the customer. Free entry point windows (click-to-WhatsApp ads) allow 72 hours of free messaging.
- Cloud API throughput is 80 messages per second per number by default, up to 1,000 by automatic upgrade; templates and quality set business-initiated limits; a pair rate limit applies per recipient.
- Since 2026-01-15 the WhatsApp Business Solution Terms prohibit "AI Providers" from offering a general-purpose AI assistant as the primary functionality through the Business Solution (decided at Meta's sole discretion). AI used as part of a business's own customer service remains allowed.

## Applies When

Sending or receiving WhatsApp messages through the Cloud API (directly or through a provider), creating templates, running campaigns, building a WhatsApp chatbot, or estimating messaging cost.

## Controls

| ID | Rule | Sev |
|---|---|---|
| MET-03.1 | Business-initiated messages require explicit, recorded opt-in per phone number (source, timestamp, wording, channel); opt-out keywords in every supported language are honored immediately and stored; purchased lists are never used (see `email-compliance`, `LEG-04.8`) | C |
| MET-03.2 | Free-form (non-template) messages are sent only inside the 24-hour customer service window opened by the user's last message; the server checks the window before sending and otherwise uses an approved template | H |
| MET-03.3 | Templates are governed in the repository with name, language, category, body, variables, approval status and owner; categories are honest (a utility template with promotional content is treated and billed as marketing); variables are validated | H |
| MET-03.4 | Phone number quality rating and messaging limit tier are monitored; campaigns pause automatically when quality drops; sends respect throughput, tier and pair rate limits | M |
| MET-03.5 | Cost is modelled and controlled per category, country and message type with the October 2026 changes (billed service messages and in-window utility templates); budgets, alerts and per-tenant caps exist; chatbot replies are counted as billable messages | H |
| MET-03.6 | Status webhooks (sent, delivered, read, failed) are stored per message id; failures are classified; sends are idempotent in the product (stored intent and provider id) so retries never duplicate a message | H |
| MET-03.7 | Content follows the WhatsApp Business Messaging Policy and Commerce Policy: no prohibited or restricted goods and services, no spam or deceptive content, no sensitive data in templates beyond what the policy allows | H |
| MET-03.8 | Inbound text, filenames and media are untrusted input: size and type limits, antivirus scanning, no automatic execution or link following, private storage (`input-hardening`, `storage-uploads`) | H |
| MET-03.9 | Message content and media are stored only as needed, with a retention schedule, access control, export and deletion on request; media downloads happen promptly because media ids expire (`privacy-program`) | M |
| MET-03.10 | A human handoff path exists with business hours, SLA and a recorded handoff state; the bot is silenced during human takeover | M |
| MET-03.11 | The business display name, number registration (two-step PIN stored encrypted), migration and restrictions are documented and match Meta's rules | M |
| MET-03.12 | Language handling is explicit: templates exist per supported locale, the user's language is stored with consent, and the fallback behavior is defined | L |
| MET-03.13 | A product-design review confirms the WhatsApp use is the business's own customer service or notifications and not a general-purpose AI assistant offered as the primary functionality | C |
| MET-03.14 | Click-to-WhatsApp and other free entry point windows are tracked so free-window messages are not mistaken for billable ones and conversely | M |
| MET-03.15 | Tests use test numbers and recorded, signed webhook fixtures; the webhook endpoint is load-tested for status volume (about three status webhooks per message sent plus replies) | M |

## Detection

- `bash .agents/audit/scan.sh meta` finds unofficial libraries, webhook handlers without signatures or dedupe, and tokens in code.
- Review the send path: is there a window check, an opt-in lookup and a template registry?
- Review monthly cost reports against the model; look for free-form sends outside the window.
- Meta Business Manager: quality rating, limit tier, template statuses, policy notices.

## Fix Recipes

- `whatsapp_contacts(phone_hash, opt_in_at, opt_in_source, opt_in_text_version, opt_out_at)` and `whatsapp_windows(phone_hash, last_inbound_at)`; a single `WhatsAppSender` service refuses free-form sends when `now - last_inbound_at > 24h` and refuses business-initiated sends without opt-in.
- Template registry file (`docs/whatsapp/templates.md` or code) with category and approval status; CI check that code only references registered templates.
- `whatsapp_messages(id, tenant_id, to_hash, direction, type, template, provider_message_id, status, cost_category, created_at)` with a unique idempotency key per send intent; the status webhook updates rows.
- Cost guard: estimate cost before bulk sends; hard stop at the tenant budget; alert at 80 percent.
- Opt-out handling: keyword table per locale (for example `STOP`, `BAJA`, `PARAR`, `CANCELAR`) and a global suppression check before every business-initiated send.
- Handoff: conversation state `bot | human | closed`; inbound messages in `human` are routed to agents only.

## Verification

- Sending a free-form message 25 hours after the last inbound fails in the sender; a template send succeeds only with opt-in.
- An opt-out keyword suppresses all later business-initiated sends (test).
- A duplicate send intent produces one provider call; a duplicate status webhook changes nothing.
- The monthly cost report matches the model within the agreed tolerance.

## Anti-Patterns & Traps

- Treating the 24-hour window as free after 2026-10-01 and not budgeting AI replies.
- "Utility" templates carrying promotions.
- Storing opt-in as a boolean without source and wording.
- Sending broadcasts at full speed and discovering the quality rating drop afterwards.
- Offering a general-purpose AI assistant as the product on WhatsApp.
- Downloading media long after the webhook, when the media id has expired.

## Remediation Prompt

`prompts/remediation/36-whatsapp-messaging.md`
