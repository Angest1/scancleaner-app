---
name: meta-platform
description: Router and core rules for integrating the Meta platform (Graph API, WhatsApp Business Platform, Facebook Login, Pixel and Conversions API) - app ownership and business verification, least-privilege permissions and App Review, server-side tokens, signed webhooks with idempotent processing, API versioning, data deletion callbacks, consent for Meta SDKs, policy tracking. Read before creating or changing a Meta app, tokens, webhooks, permissions, Graph API calls or any Meta SDK or Pixel.
metadata:
  kind: guardrail
  role: router
  pack: integrations
---

# Meta Platform Guardrail

## Purpose & Scope

Meta integrations fail in predictable ways: a leaked app secret or token, an unsigned webhook that anyone can forge, a duplicate-processing bug from retried deliveries, an app suspended for policy, a permission request rejected at App Review, a Graph API version that quietly expires. This skill sets the baseline for any Meta app. WhatsApp onboarding of customers is owned by `whatsapp-embedded-signup`, and WhatsApp messaging rules by `whatsapp-messaging`.

Verified facts (October 2026; re-check, Meta changes terms and pricing often): webhooks use a GET handshake (`hub.mode`, `hub.verify_token`, `hub.challenge`) and sign every POST with `X-Hub-Signature-256` (HMAC-SHA256 of the raw body keyed with the app secret); failed deliveries are retried with decreasing frequency for up to 7 days and duplicates are expected; one callback URL per app; the app must also be subscribed to each WhatsApp Business Account.

## Applies When

A Meta app exists or is planned; code calls `graph.facebook.com`; Facebook Login, the Facebook JS SDK, Meta Pixel, Conversions API or a WhatsApp webhook is present.

## Controls

| ID | Rule | Sev |
|---|---|---|
| MET-01.1 | The Meta app belongs to the legal entity's verified Business portfolio, with at least two admins using two-factor authentication; no app is owned only by a personal account | H |
| MET-01.2 | Development, staging and production use separate apps; production is Live, test apps never touch real customers; Business Verification and Advanced Access are completed before launch where the product needs them | H |
| MET-01.3 | Only the permissions the product uses are requested (for example `whatsapp_business_messaging`, `whatsapp_business_management`, `business_management`); each has an App Review justification and demo; unused permissions are removed | M |
| MET-01.4 | App secret, system-user tokens, page and user tokens are server-side only: never in client bundles, mobile apps, repositories, logs or URLs; stored encrypted; rotation procedure documented and tested | C |
| MET-01.5 | The webhook GET handshake uses a random verify token kept apart from the app secret; every POST is verified with `X-Hub-Signature-256` over the raw request body, compared in constant time, and rejected before any parsing or side effect | C |
| MET-01.6 | Webhook handlers answer 200 quickly and process asynchronously; events are deduplicated by event or message id (retries run up to 7 days); batches (up to 1,000 entries, 3 MB) and unknown event types are handled safely | H |
| MET-01.7 | The webhook route has its own rate limit and body-size cap, no cookie authentication and no CSRF dependency; mutual TLS for webhooks is used where Meta offers it for the app | M |
| MET-01.8 | The Graph API version is pinned in one configuration constant; upgrades are scheduled before the version is retired and verified against the changelog; unversioned calls are avoided | M |
| MET-01.9 | API errors are classified (rate limit, permission, token, transient); retries use backoff with jitter; non-idempotent calls are never retried blindly; `fbtrace_id` is logged for support | M |
| MET-01.10 | Apps using Facebook Login register a Data Deletion callback (or instructions URL) and a Deauthorize callback, verify `signed_request`, delete or anonymize data and return a status or confirmation code; privacy policy and terms URLs are set and current | H |
| MET-01.11 | The Facebook SDK, Meta Pixel and Conversions API load or send only after consent; server events use normalized, SHA-256 hashed identifiers with an `event_id` for deduplication and no sensitive categories (see `tracking-consent`, `third-party-privacy`) | H |
| MET-01.12 | Only official APIs are used; unofficial WhatsApp or Facebook automation libraries, scraping and personal-account bots are forbidden | H |
| MET-01.13 | A policy register lists the Meta documents the integration depends on (Platform Terms, Developer Policies, WhatsApp Business Solution Terms, Messaging and Commerce Policies) with an owner and a quarterly review | M |
| MET-01.14 | App Dashboard alerts, review status, restrictions and quality notices go to a monitored mailbox; a recovery plan exists for a disabled app, lost admin or revoked token | M |
| MET-01.15 | Tokens, secrets, phone numbers and message content are redacted in logs; token creation, rotation and revocation are audit-logged (`logging-audit`) | M |
| MET-01.16 | Tests use Meta test apps and test numbers and signed webhook fixtures, and cover signature rejection, duplicate delivery and out-of-order events | M |

Skill index:

| Skill | Owns |
|---|---|
| `whatsapp-embedded-signup` | onboarding customers' WhatsApp Business Accounts through Embedded Signup (Tech Providers) |
| `whatsapp-messaging` | opt-in, templates, the 24-hour window, quality and limits, pricing, media, policy |

## Detection

- `bash .agents/audit/scan.sh meta` finds Meta tokens in code, webhooks without signature checks, hard-coded verify tokens, unversioned Graph calls, SDKs loaded without consent, unofficial WhatsApp libraries and app secrets near client code.
- Review the App Dashboard: app roles and 2FA, permissions and review status, webhook subscriptions, mode, alerts, data deletion settings.
- Replay a webhook with a wrong signature, a stale duplicate and a batch of 1,000 entries.

## Fix Recipes

Webhook endpoint (Node, raw body is required; adapt to the stack):

```ts
app.get('/webhooks/meta', (req, res) => {
  const { 'hub.mode': mode, 'hub.verify_token': token, 'hub.challenge': challenge } = req.query;
  if (mode === 'subscribe' && token === process.env.META_VERIFY_TOKEN) return res.status(200).send(String(challenge));
  res.sendStatus(403);
});
app.post('/webhooks/meta', express.raw({ type: 'application/json', limit: '3mb' }), (req, res) => {
  const sig = req.get('x-hub-signature-256') ?? '';
  const expected = 'sha256=' + crypto.createHmac('sha256', process.env.META_APP_SECRET!).update(req.body).digest('hex');
  const ok = sig.length === expected.length && crypto.timingSafeEqual(Buffer.from(sig), Buffer.from(expected));
  if (!ok) return res.sendStatus(401);
  res.sendStatus(200);                       // acknowledge first
  queue.add('meta-event', req.body);         // verify again nothing, process async, dedupe by id
});
```

- Laravel: verify with `hash_equals` over `$request->getContent()` in middleware before the controller; exclude the route from CSRF; queue a job per event.
- Dedupe table `meta_events(event_id UNIQUE, received_at)`: insert first, skip on conflict.
- Tokens: store encrypted at rest with a key outside the database; use system-user tokens with minimal assets; keep a rotation runbook.
- Consent gating: do not include `connect.facebook.net` scripts until the user opts in (see `tracking-consent`).

## Verification

- A POST with a wrong or missing signature returns 401 and causes no side effect; a correct one succeeds.
- Delivering the same event twice produces one effect; a 1,000-entry batch is processed within limits.
- No Meta token or secret appears in the repository, client bundle or logs (`scan.sh secrets`, `scan.sh meta`).
- The data deletion callback returns a status URL and deletes test data.

## Anti-Patterns & Traps

- Verifying the signature over re-serialized JSON instead of the raw bytes.
- Using the app secret as the verify token, or hard-coding either.
- Doing the work before answering 200, so Meta retries and duplicates arrive.
- One Meta app for development and production.
- Embedding a long-lived token in a mobile or web client "because it is only a test".
- Unofficial WhatsApp libraries: a ban risk and a policy violation.

## Remediation Prompt

`prompts/remediation/34-meta-platform.md`
