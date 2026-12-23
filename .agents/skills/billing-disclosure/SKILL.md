---
name: billing-disclosure
description: Make subscription and renewal terms impossible to miss and easy to cancel - disclosure next to the pay button, explicit consent, confirmation email, same-medium cancellation, renewal reminders, refund policy, MercadoPago subscription handling. Read before touching checkout, pricing, plans or cancellation.
metadata:
  kind: guardrail
  pack: legal
---

# Billing Disclosure Guardrail

## Purpose & Scope

Hidden or distant renewal terms lead to refunds of every renewal, chargebacks and regulatory exposure: US ROSCA violations are enforced as FTC Act violations (up to USD 53,088 per violation), and state auto-renewal laws (for example California's) can treat non-compliant renewals as unconditional gifts. The FTC's 2024 click-to-cancel rule was vacated by the Eighth Circuit in July 2025, but ROSCA and state laws still apply; verify the current state. Chile's consumer law (Ley 19.496) governs adhesion contracts, abusive clauses and remote-purchase withdrawal rights; confirm specifics with counsel.

## Applies When

Any paid plan, trial, subscription, auto-renewal, price change, coupon, refund or cancellation flow exists.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-05.1 | Next to the pay button, visible without clicking: all-in price in local currency with taxes, billing period, "renews automatically until cancelled", renewal price and date, how to cancel | C |
| LEG-05.2 | Consent is affirmative: an unchecked checkbox or a button that states the commitment (for example "Subscribe: 10 USD per month, renews monthly"); the consent text version is stored | C |
| LEG-05.3 | Immediately after purchase an email states price, period, next renewal date, cancellation instructions and refund policy; it is retained | H |
| LEG-05.4 | Cancellation works in the same medium as sign-up, in no more steps than sign-up, with no forced call, chat or retention wall; access continues until the paid period ends | C |
| LEG-05.5 | Reminders: before annual renewals and before a trial converts to paid; a receipt for every charge | H |
| LEG-05.6 | Refund and cancellation policy page is linked at checkout and states withdrawal rights or the documented exception | H |
| LEG-05.7 | Price increases are announced in advance and take effect only after the notice period; silent increases are forbidden | M |
| LEG-05.8 | Free trials state the conversion date and price; no card is charged earlier than disclosed | H |
| LEG-05.9 | MercadoPago subscription lifecycle (authorized, paused, cancelled, failed) is mapped to entitlements, and app-side cancellation calls the provider API | H |
| LEG-05.10 | Tax documents (for Chile: boleta or factura electrónica, IVA) are issued and retained per accountant guidance | M |
| LEG-05.11 | No dark patterns in the funnel: no confirmshaming, fake countdowns, hidden fees or hard-to-find cancel link | M |

## Detection

- Read the checkout component and the server code that creates the subscription; screenshot the pay screen at 320 px and desktop.
- `grep -rniE "renew|cancel|trial|auto" app resources src` to find copy and flows; check the cancel path exists in the UI, not only in support email.

## Fix Recipes

- Put a `PriceDisclosure` component directly above the pay button, fed by the same plan config the server charges (one source of truth).
- Store `consents(user_id, type, text_version, price, currency, accepted_at, ip_hash)` and create the row in the same transaction as the subscription.
- Scheduler job sends renewal reminders N days before the charge date for non-monthly plans.
- Cancellation endpoint: set `cancel_at_period_end`, call the provider, send a confirmation email, keep access until the period end.

## Verification

- End-to-end test: purchase shows disclosure text, consent row exists, confirmation email is queued with required fields.
- End-to-end test: cancel in the UI results in provider cancellation and a confirmation email.
- Manual: a person unfamiliar with the product finds renewal terms and the cancel path in under 30 seconds.

## Anti-Patterns & Traps

- Terms only inside a linked Terms of Service.
- Price shown without tax or in another currency than charged.
- "Contact support to cancel".
- Client-side-only entitlement after cancellation.

## Remediation Prompt

`prompts/remediation/05-subscription-disclosure.md`
