---
name: logging-audit
description: Implement structured logging with PII and secret redaction, an append-only audit trail for security and billing events, log injection protection and retention. Read before adding logging, error reporting, audit features or changing log storage and rotation.
metadata:
  kind: guardrail
  pack: security
---

# Logging and Audit Guardrail

## Purpose & Scope

Logs are both the incident investigator's best tool and a privacy liability. They must be useful (correlated, structured), safe (redacted, access-controlled) and bounded (rotated, retained by policy). The audit trail records who did what, to what, when and with what result.

## Applies When

Request logging, error handling, background jobs, admin actions, authentication events, billing events, data exports and deletions, container log configuration.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-09.1 | Logs are structured (JSON) and carry request id, route, status, latency, pseudonymous user id and tenant id; bodies are not logged by default | M |
| SEC-09.2 | A central redaction filter removes passwords, tokens, cookies, `Authorization`, card data, API keys, session codes, and masks emails, phones and precise coordinates; a unit test covers it | H |
| SEC-09.3 | An append-only audit log records login success and failure, MFA events, password and email changes, role changes, admin actions, billing events, share-link creation, exports and deletions | H |
| SEC-09.4 | The audit store cannot be updated or deleted by the application role, or is hash-chained so tampering is detectable | M |
| SEC-09.5 | Newlines and control characters in user data are neutralized before logging; production log level is info or higher | M |
| SEC-09.6 | Retention is defined per log class (for example application 30 to 90 days, audit 1 to 2 years) and enforced by jobs; container logs rotate (`max-size`, `max-file`) | H |
| SEC-09.7 | Log files are not web-accessible, are access-controlled and ship off the host to a separate store | H |
| SEC-09.8 | Frontend error reports are scrubbed, carry no replay and exclude personal data (see `tracking-consent`) | M |
| SEC-09.9 | Validation failures log field names and error codes, not payload values | M |

## Detection

- `rg -n "Log::|logger\.|console\.log|print_r|var_dump|dd\(" ` for risky logging; review those that touch requests or users.
- Inspect log samples from a login, a failed payment and an error for secrets or personal data.
- Check Docker logging driver options and disk usage of log directories.

## Fix Recipes

- Laravel: a Monolog processor that redacts configured keys recursively; `storage/logs` outside the web root; an `audit_logs` table with a restricted database role.
- Node: `pino` with `redact` paths and a request-id hook.
- Compose: `logging: { driver: json-file, options: { max-size: "10m", max-file: "5" } }`.
- Audit events through one `AuditLogger` service used by all modules.

## Verification

- Redaction unit tests pass with fixtures containing every sensitive key type.
- Attempting `UPDATE` or `DELETE` on the audit table as the app role fails.
- A retention test removes expired entries and keeps recent ones.

## Anti-Patterns & Traps

- Logging full request bodies "for debugging".
- Logging tokens inside URLs (query strings end up in access logs).
- Audit entries written inside the same transaction that can roll back and erase evidence.

## Remediation Prompt

`prompts/remediation/19-logging-audit.md`
