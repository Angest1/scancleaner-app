---
name: monitoring-incident
description: Set up monitoring, alerting, privacy-safe error tracking, tested backups and an incident response runbook with notification triggers, key rotation and kill switches. Read before launch, after an incident, or when changing infrastructure, backup or alerting.
metadata:
  kind: guardrail
  pack: ops
---

# Monitoring and Incident Response Guardrail

## Purpose & Scope

You need to know quickly when something breaks or is attacked, recover from data loss, and respond to incidents in a rehearsed way. Privacy laws (Chile Ley 21.719, GDPR) add notification duties, so the runbook is also a compliance artifact.

## Applies When

Launches, infrastructure changes, new critical flows (checkout, login, tracking), incidents, quarterly reviews.

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-02.1 | External uptime and synthetic checks cover login, checkout and the main API, plus TLS certificate and domain expiry alerts | H |
| OPS-02.2 | Error tracking is enabled with PII scrubbing, release tagging and private source-map upload; replay is off | M |
| OPS-02.3 | Metrics and alerts cover 5xx rate, p95 latency, queue depth, database connections, disk, memory, rate-limit spikes, auth failure spikes, webhook failures and provider quota burn | H |
| OPS-02.4 | Public health endpoints return minimal status; detail is internal only | M |
| OPS-02.5 | Backups of databases and object storage are automated, encrypted, stored off the host, retained per policy and restore-tested at least quarterly with recorded RPO and RTO | C |
| OPS-02.6 | `docs/incident-response.md` defines severities, roles, contacts, containment steps, secret rotation checklist, communication templates and regulator and user notification triggers | H |
| OPS-02.7 | Dependency and image vulnerability alerts have owners and response times (critical within 48 hours) | M |
| OPS-02.8 | Kill switches and fast actions exist: revoke all sessions, rotate keys, disable a feature flag, enable maintenance mode with 503 and `Retry-After` | H |
| OPS-02.9 | A breach register records each incident, impact, notifications made and corrective actions | M |
| OPS-02.10 | Post-incident reviews produce tracked fixes within one week | L |

## Detection

- Inspect alert rules and last firing; run a restore drill into a scratch environment.
- Review the runbook for named owners and working contact channels.
- Trigger a harmless synthetic failure and confirm the alert reaches a human.

## Fix Recipes

- Self-hosted stack option: Uptime Kuma for checks, GlitchTip or Sentry with scrubbing, Prometheus plus Grafana or a hosted equivalent for metrics.
- Backup recipe: `pg_dump` or physical backup with encryption (age or gpg) to object storage in another provider, plus object-store replication; schedule a monthly restore job.
- Runbook skeleton from `templates/validation-report.md` plus the sections above; keep it in the repository.

## Verification

- Restore drill log with date, duration and data check.
- Alert test evidence (screenshot or log) stored with the release report.
- Runbook reviewed in the last 6 months.

## Anti-Patterns & Traps

- Backups never restored.
- Alerts routed to an unread inbox.
- Error tracker configured to capture request bodies and user emails.
- No plan for rotating a compromised key at 3 a.m.

## Remediation Prompt

`prompts/remediation/20-monitoring-backups-incident.md`
