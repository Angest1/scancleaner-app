---
name: hardening-baseline
description: Router and definition of done for the security guardrails. Lists the SEC and OPS skills and a fast checklist for any new endpoint, auth flow, upload, webhook or deployment change. Read before adding a public surface or when preparing a security review.
metadata:
  kind: guardrail
  role: router
  pack: security
---

# Hardening Baseline Guardrail

## Purpose & Scope

One entry point for the security guardrails. It complements `security-review` (threat modeling) and `security-audit` (deep audit) by providing concrete, checkable controls that every project in the portfolio meets by default.

For vague requests, new modules and large refactors of a web, SaaS or API project, read `reframe-app` first (when installed): it turns them into named techniques with budgets.
A new product starts from the presets in its lexicon (`#presets`). The controls below still decide whether the result is safe.

## Applies When

Adding or changing any route, authentication or session flow, upload, webhook, queue consumer, cache, realtime stream, container or reverse-proxy configuration, or mobile client.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-00.1 | Every new public endpoint passes the Endpoint Checklist below before merge | H |
| SEC-00.2 | The security guardrail skills that match the change were read and their controls checked | M |
| SEC-00.3 | Each fixed vulnerability has a regression test (`security-review` rule) | H |
| SEC-00.4 | Every security control (CSRF check, session and role check, rate limit, permission and ownership filter, size or count cap, signature check) has a test that fails when that control is removed or inverted, with the right outcome asserted (403, 429, nothing written). It is proved with a targeted mutation when the phase closes; a control that works but that no test protects counts as open | H |
| SEC-00.5 | Records with a lifecycle (quotes, orders, invoices, subscriptions, accounts) follow the transition table of the specification: the server refuses every transition and side effect the table does not allow (payments, documents, notifications), the write is conditional on the expected state (`UPDATE ... WHERE id = ? AND status = ?`, zero rows means conflict), and tests cover the forbidden transitions, not only the allowed ones | H |

Endpoint Checklist (the lightweight variant for any request handler):

1. Authentication required unless explicitly public; authorization checked server-side, scoped by tenant and owner.
2. Rate limit tier assigned (`rate-limiting`); auth routes at most 5 attempts per 15 minutes.
3. Input schema with length, count, range and depth bounds; body size cap (`input-hardening`).
4. Output encoded for its context (including neutralizing CSV/spreadsheet formula prefixes `=`, `+`, `-`, `@`, `\t`, `\r` — `input-hardening`); no stack traces or internals in errors.
5. No secret in code, logs, URL or frontend bundle (`key-hygiene`).
6. Personal data minimal, logged without PII, covered by retention (`privacy-program`, `logging-audit`).
7. Response caching decided deliberately (`cache-realtime`); personal responses `no-store`.
8. Route registered in the endpoint inventory with auth, role and limit (`endpoint-inventory`).
9. Tests cover 401, 403, cross-tenant 404, oversize 413, rate limit 429, and were proven fail-to-pass (`test-integrity`); each control has a test that fails without it (SEC-00.4).
10. The action is allowed in the record's current state, checked on the server, and forbidden states are tested (SEC-00.5).

Skill index:

| Skill | Owns |
|---|---|
| `key-hygiene` | hardcoded secrets, env vars, bundle and git exposure |
| `rate-limiting` | global and auth limits, proxy IP trust, quotas |
| `input-hardening` | validation, payload caps, sanitization, SSRF |
| `auth-hardening` | passwords, JWT and sessions, MFA, OAuth, tokens |
| `web-hardening` | headers, CORS, cookies, source maps, TLS, error handling |
| `tenant-isolation` | RLS, multi-tenant scoping, admin separation |
| `endpoint-inventory` | route inventory, debug and legacy endpoint removal |
| `storage-uploads` | object storage, upload validation, signed URLs |
| `logging-audit` | structured logs, redaction, audit trail, retention |
| `cache-realtime` | caching safety, SSE and streaming limits |
| `payments-security` | checkout, webhooks, entitlement state, PCI scope |
| `supply-chain-hygiene` | lockfiles, audits, CI pinning, SBOM, image scanning |
| `container-vps-hardening` | Docker, Traefik, shared VPS, host |
| `rust-web-stack` | Axum, sqlx on SQLite, Askama, Alpine.js and htmx, headless Chromium in containers |
| `machine-budget` | heavy local jobs (workspace builds, mutation runs, container builds) inside a RAM, disk and parallelism budget |
| `monitoring-incident` | monitoring, alerts, backups, incident response |
| `android-hardening` | Android client security and distribution |
| `destructive-operations` | plan, confirmation, recovery and denylist for anything that deletes or purges |
| `desktop-app-hardening`, `local-privilege-ipc`, `desktop-release` | desktop shells, privileged local components, desktop artifacts |

## Detection

Run `bash .agents/audit/scan.sh all` for the static heuristics, then the per-skill detection steps.

## Fix Recipes

Each skill carries stack-specific recipes. Prefer platform features over new dependencies (`minimal-change`).

## Verification

Run the project's native pipeline plus the security tests; attach evidence to the release report (`templates/validation-report.md`).

## Anti-Patterns & Traps

- Security as a final-week audit instead of a per-change checklist.
- A control that works today with no test behind it: the next refactor removes it and the suite stays green. Real case: the login refused a forged CSRF token, and deleting that check broke no test.
- States that exist only as names: a rejected or expired quote could still be approved and take payments, because nobody had written which transitions are allowed.
- Controls that exist in one service but not in its sibling.
- Trusting the proxy, WAF or UI to cover a missing server-side check.

## Remediation Prompt

`prompts/remediation/11-full-security-audit.md`
