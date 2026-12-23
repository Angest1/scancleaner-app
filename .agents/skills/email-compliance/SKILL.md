---
name: email-compliance
description: Make marketing and transactional email lawful and deliverable - unsubscribe links, one-click headers, suppression lists, consent records, sender authentication, SMS and WhatsApp opt-outs. Read before sending any email or adding a newsletter, notification or campaign.
metadata:
  kind: guardrail
  pack: legal
---

# Email Compliance Guardrail

## Purpose & Scope

Commercial email without a working opt-out violates CAN-SPAM (up to USD 53,088 per email, FTC 2025 levels still applied in 2026), the Chilean consumer law on promotional email (verify the article with counsel), GDPR/ePrivacy and LatAm equivalents, and mailbox-provider rules: Gmail and Yahoo require one-click unsubscribe and authentication for bulk senders. Transactional email (receipts, password reset, security codes) is exempt from unsubscribe but must stay free of promotion.

## Applies When

The product sends newsletters, announcements, trial or renewal nudges, product updates, SMS or WhatsApp promotions.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-04.1 | Every marketing email has a visible unsubscribe link, the sender identity, a postal address and an honest subject | H |
| LEG-04.2 | Marketing emails carry `List-Unsubscribe` (https and mailto) and `List-Unsubscribe-Post: List-Unsubscribe=One-Click` headers, DKIM-signed | H |
| LEG-04.3 | The unsubscribe endpoint needs no login, uses a signed token, is idempotent and takes effect immediately | H |
| LEG-04.4 | A suppression list is checked at send time for every marketing message, enforced in the mail pipeline and not only in campaign code | C |
| LEG-04.5 | Marketing and transactional streams are separated (templates, sender address, ideally subdomain or provider stream) | M |
| LEG-04.6 | Consent for marketing is an unchecked opt-in with a stored record (timestamp, source, wording version, hashed IP); purchased lists are never used | H |
| LEG-04.7 | SPF, DKIM and DMARC are published and aligned; hard bounces and complaints suppress automatically; complaint rate stays under 0.1 percent | M |
| LEG-04.8 | SMS and WhatsApp promotions require prior express opt-in and honor STOP and equivalent keywords | H |
| LEG-04.9 | Free-trial and renewal reminder emails are classified and templated deliberately (see `billing-disclosure`) | M |

## Detection

- `bash .agents/audit/scan.sh unsubscribe` finds mail templates, mail sending code and whether unsubscribe and `List-Unsubscribe` appear.
- Review the mail provider configuration and DNS records (`dig TXT domain`, `_dmarc.domain`, DKIM selector).

## Fix Recipes

- Laravel: add a `MessageSending` event listener that returns `false` when the recipient is suppressed and the message is marked marketing; add headers with `->withSymfonyMessage(fn ($m) => $m->getHeaders()->addTextHeader('List-Unsubscribe', "<$url>, <mailto:$mailbox>")->addTextHeader('List-Unsubscribe-Post', 'List-Unsubscribe=One-Click'))`; build `$url` with `URL::signedRoute('unsubscribe', [...])`.
- Node (Nodemailer): pass `list: { unsubscribe: { url, comment: 'Unsubscribe' } }` and add the Post header via `headers`.
- Unsubscribe route accepts GET (confirmation page) and POST (one-click) and must not require CSRF tokens for the one-click POST; protect it with the signed token and rate limit.
- Store `email_suppressions(email_hash, reason, created_at)`; query it in the sending layer.

## Verification

- Send a test marketing email to a mailbox, confirm both headers with "show original", click the one-click link, confirm a second send is blocked.
- DMARC report shows alignment; test with a deliverability checker.
- Automated test: suppressed recipient never reaches the transport.

## Anti-Patterns & Traps

- Unsubscribe that routes to a login page or asks "why".
- Suppression checked in the campaign UI but bypassed by cron jobs or notifications.
- Marketing text inside the transactional template to "save a send".

## Remediation Prompt

`prompts/remediation/04-email-unsubscribe.md`
