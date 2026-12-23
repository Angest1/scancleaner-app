---
name: payments-security
description: Secure checkout and subscription billing with hosted payment fields, server-authoritative pricing, verified idempotent webhooks, entitlement state machines, reconciliation, sandbox separation and tax records (MercadoPago focus). Read before touching payments, plans, webhooks or entitlements.
metadata:
  kind: guardrail
  pack: security
---

# Payments Security Guardrail

## Purpose & Scope

Payment code protects money and card data. Keep card data out of your systems, treat the provider as the source of truth for payment status, verify every webhook and make entitlement changes idempotent and reconcilable. Disclosure and renewal rules live in `billing-disclosure`.

## Applies When

Checkout, subscriptions, plans, coupons, refunds, chargebacks, webhooks, invoices, entitlements, trial logic.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-11.1 | Card data never touches your servers or logs; hosted checkout or provider fields are used, keeping PCI scope minimal; CSP allows only provider frames | C |
| SEC-11.2 | Prices, currency, plan and tax come from server configuration; client values are ignored or verified | C |
| SEC-11.3 | Webhooks verify the provider signature (for MercadoPago, the `x-signature` HMAC with the secret and request id), enforce a timestamp window, and re-fetch the resource from the provider API instead of trusting the payload | C |
| SEC-11.4 | Webhook handling is idempotent (unique event or payment id), responds quickly and processes asynchronously with retries | H |
| SEC-11.5 | Entitlements follow an explicit state machine (trial, active, past due, paused, cancelled, refunded) with grace rules; the UI reflects it and the server enforces it | H |
| SEC-11.6 | A scheduled reconciliation compares provider and local states and alerts on drift; refunds and chargebacks revoke or flag access | H |
| SEC-11.7 | Sandbox and production credentials are separate; the app asserts at boot that production never runs with test credentials or the reverse | H |
| SEC-11.8 | Checkout creation and payment endpoints are rate-limited with card-testing protections | H |
| SEC-11.9 | Payment and subscription events are written to the audit log without card data | M |
| SEC-11.10 | Invoices and tax documents are numbered and retained per accountant guidance (Chile: SII electronic documents) | M |
| SEC-11.11 | Cancellation and refund flows call the provider API and confirm the final state before telling the user | M |

## Detection

- Locate webhook routes; read signature verification and idempotency logic.
- `rg -n "access_token|APP_USR|TEST-|x-signature|preapproval|payment_id"`; confirm secrets come from configuration.
- Replay a captured webhook with a wrong signature and with an old timestamp; send the same event twice.

## Fix Recipes

- Table `payment_events(provider, event_id UNIQUE, received_at, processed_at, payload_hash)`; insert first, skip if duplicate, process in a job.
- Verification helper computes the HMAC over the documented template (`id`, `request-id`, `ts`) and compares in constant time; reject stale `ts`.
- Daily job lists provider subscriptions and compares them to local rows.
- Boot guard: `if (production && token.startsWith('TEST-')) throw`.

## Verification

- Tests: bad signature returns 401; duplicate event is a no-op; stale timestamp is rejected; amount tampering in the client is ignored.
- Reconciliation test with a seeded drift raises an alert.

## Anti-Patterns & Traps

- Granting access from the browser redirect instead of the verified provider state.
- Trusting the webhook body without fetching the payment.
- One credential set shared by staging and production.
- Retrying side effects without idempotency.

## Remediation Prompt

`prompts/remediation/22-payments-webhooks.md`
