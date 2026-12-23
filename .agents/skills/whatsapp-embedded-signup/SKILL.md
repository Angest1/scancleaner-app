---
name: whatsapp-embedded-signup
description: Implement WhatsApp Embedded Signup for onboarding customers' WhatsApp Business Accounts as a Tech Provider - Facebook Login for Business configuration, FB.login with config_id, server-side code exchange, WA_EMBEDDED_SIGNUP event handling, tenant binding, subscribed_apps and phone registration, token lifecycle, offboarding and customer disclosure. Read before building or changing a customer onboarding flow that connects WhatsApp numbers through Meta.
metadata:
  kind: guardrail
  pack: integrations
---

# WhatsApp Embedded Signup Guardrail

## Purpose & Scope

Embedded Signup lets a software provider (a Tech Provider or Solution Partner) onboard its customers' WhatsApp Business Accounts inside its own product. The flow hands the provider credentials for another business's messaging assets, so every step must bind to the right customer, keep secrets on the server and be reversible. Current flow (Embedded Signup v4, October 2026): create a Facebook Login for Business configuration (`config_id`), launch `FB.login` with `response_type: 'code'`, receive the authorization `code` in the browser, exchange it server-side at `/oauth/access_token` with the app id and secret, receive WABA and phone number ids through the `WA_EMBEDDED_SIGNUP` browser event, subscribe the app to the customer's WABA (`POST /{WABA_ID}/subscribed_apps`) and register the number (`POST /{PHONE_NUMBER_ID}/register`) when the selected flow requires it. Confirm each step against Meta's current implementation guide before shipping; step details and versions change.

## Applies When

The product connects customers' WhatsApp numbers or WABAs (SaaS, CRM, chatbot platforms, notification services). Not needed when the business only uses its own WhatsApp number (`meta-platform` and `whatsapp-messaging` suffice).

## Controls

| ID | Rule | Sev |
|---|---|---|
| MET-02.1 | Prerequisites are met and recorded: verified Business portfolio, Tech Provider app with the needed Advanced Access permissions through App Review, a Facebook Login for Business configuration for Embedded Signup with the required assets, and the HTTPS domain and OAuth redirect URIs allowlisted | H |
| MET-02.2 | The browser initializes the Facebook SDK once with the app id and the pinned version, and enables the signup button only after `FB.init` completes; `config_id` and extras follow Meta's current guide and are environment-specific | M |
| MET-02.3 | The authorization `code` is sent to the server immediately and exchanged there through `/oauth/access_token` with the app id and secret; the app secret and business tokens never reach the browser, logs or error reports | C |
| MET-02.4 | The `WA_EMBEDDED_SIGNUP` message event is accepted only from Meta origins, parsed defensively, and its ids are treated as hints: the server confirms with the business token that the WABA and phone number belong to the authorized assets before storing them | H |
| MET-02.5 | The onboarding session is bound to the authenticated tenant with a server-generated state or nonce, single use and short lived; the result is stored only under that tenant, so a code or id cannot be attached to another customer | C |
| MET-02.6 | Post-signup steps are idempotent and ordered as a state machine (authorized, subscribed, registered, active): store the token encrypted, read WABA and phone details, subscribe the app to the WABA, register the number (PIN stored encrypted) when required, and retry failed steps without creating duplicates | H |
| MET-02.7 | Tokens, WABA ids and phone number ids are stored per tenant with row-level isolation; incoming webhooks map `waba_id` and `phone_number_id` to a tenant through the verified mapping, and unknown ids are dropped and logged (`tenant-isolation`) | C |
| MET-02.8 | Token lifecycle is managed: duration chosen deliberately, validity monitored, revocation and deauthorization handled by stopping sends and deleting tokens, and a documented offboarding procedure exists | H |
| MET-02.9 | Before the popup opens the customer sees what access they grant, in what role the provider acts (processor), the terms and data processing addendum, the billing model and how to disconnect; connected assets are listed in the product | H |
| MET-02.10 | The billing model is defined and visible (customer-owned payment method on the WABA versus provider credit line) and reconciled; no number goes live without it | M |
| MET-02.11 | Abandoned, cancelled and partial flows are handled: the user can resume, no duplicate assets are created, and Meta error codes map to actionable messages | M |
| MET-02.12 | Supported variants (new number, existing WhatsApp Business App number through coexistence, number migration) are documented, tested and explained to customers, including display-name and number restrictions | M |
| MET-02.13 | Staging uses a separate app and configuration; the Embedded Signup version in use is recorded and the Meta changelog is reviewed quarterly | M |

## Detection

- `bash .agents/audit/scan.sh meta` reports `WA_EMBEDDED_SIGNUP` listeners without an origin check, `FB.login` files that also contain secrets, and tokens or secrets near client code.
- Read the onboarding endpoints: where the code is exchanged, where ids are stored, how the tenant is bound, what happens when a step fails.
- Run the flow twice for the same tenant and for two tenants in parallel; inspect the stored mapping.

## Fix Recipes

Browser (adapt to the framework; the sequence is what matters):

```js
window.fbAsyncInit = () => FB.init({ appId: APP_ID, autoLogAppEvents: false, xfbml: false, version: GRAPH_VERSION });

const META_ORIGINS = ['https://www.facebook.com', 'https://web.facebook.com'];
window.addEventListener('message', (event) => {
  if (!META_ORIGINS.includes(event.origin)) return;                // origin check
  let data; try { data = JSON.parse(event.data); } catch { return; }
  if (data.type === 'WA_EMBEDDED_SIGNUP') report(data.data);       // ids are hints; the server verifies
});

function launch(state) {
  FB.login((res) => { const code = res.authResponse?.code; if (code) sendToServer({ code, state }); },
    { config_id: CONFIG_ID, response_type: 'code', override_default_response_type: true, extras: { setup: {} } });
}
```

Server (steps; use the pinned Graph version):

1. Verify `state` belongs to the logged-in tenant and is unused; mark it used.
2. `GET /oauth/access_token?client_id=APP_ID&client_secret=APP_SECRET&code=CODE` and store the returned business token encrypted; never log it.
3. Confirm the WABA and phone number with that token before saving the ids under the tenant.
4. `POST /{WABA_ID}/subscribed_apps` (and a per-tenant override callback only if the product needs one).
5. `POST /{PHONE_NUMBER_ID}/register` with `messaging_product: "whatsapp"` and a generated PIN when the flow requires it; store the PIN encrypted.
6. Persist the state machine; a scheduled job retries stuck steps and alerts after N failures.

Webhook routing: resolve the tenant from the verified `phone_number_id` mapping, never from the payload alone.

## Verification

- Two tenants onboard in parallel without crossing ids or tokens (test).
- A forged `WA_EMBEDDED_SIGNUP` message from another origin is ignored; forged ids fail server confirmation.
- Replaying a `code` or a used `state` fails; a half-finished flow resumes without duplicates.
- Revoking access in Meta stops sends and clears tokens in the product.

## Anti-Patterns & Traps

- Exchanging the code in the browser or calling the Graph API with the app secret from the client.
- Trusting `waba_id` and `phone_number_id` from the browser event as proof of ownership.
- A global "current onboarding" variable shared between sessions.
- Registering the number and never subscribing the app to the WABA (no webhooks arrive).
- Keeping tokens after a customer disconnects.
- Shipping without a billing model, then discovering who pays Meta.

## Remediation Prompt

`prompts/remediation/35-whatsapp-embedded-signup.md`
