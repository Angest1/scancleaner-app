---
name: endpoint-inventory
description: Build and maintain the endpoint inventory, enforce deny-by-default routing and remove debug, test, legacy and exposed-file endpoints from production. Read before adding routes, deploying, or auditing a legacy project for forgotten surfaces.
metadata:
  kind: guardrail
  pack: security
---

# Endpoint Inventory Guardrail

## Purpose & Scope

You cannot protect surfaces you do not know about. The inventory lists every route with its auth, role, rate tier and owner, and a probe confirms that debugging and sensitive paths are not reachable from the internet.

## Applies When

New routes, framework upgrades, deployments, old projects being revived, or any security review.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-07.1 | `docs/endpoints.md` is generated from the framework route list and lists method, path, auth, role, rate tier and owner; CI fails when it drifts | M |
| SEC-07.2 | Routing is deny-by-default: authentication is applied globally and public routes are explicitly marked | H |
| SEC-07.3 | Debug and admin tooling (Telescope, Horizon, Ignition, profilers, Swagger UI, GraphQL playground and introspection, actuator, metrics, queue dashboards) are disabled or restricted by auth and network in production | C |
| SEC-07.4 | Sensitive files are not served: `.env`, `.git`, backups and dumps, logs, lockfiles in web root, `phpinfo` | C |
| SEC-07.5 | Legacy, unused and duplicated endpoints and API versions are deleted, not just hidden | M |
| SEC-07.6 | Unneeded HTTP methods are blocked (TRACE, unexpected OPTIONS); GET and HEAD never change state | M |
| SEC-07.7 | Health endpoints return minimal data publicly; detailed health and metrics are reachable only on the internal network | M |
| SEC-07.8 | Webhook endpoints verify signatures, enforce a replay window and process idempotently | H |
| SEC-07.9 | Each public endpoint has a short abuse analysis (limits, payload cap, enumeration, cost) in the inventory | M |
| SEC-07.10 | The reverse proxy exposes only declared services; dashboards and admin ports are not published | H |

## Detection

- Laravel `php artisan route:list --json`; Next.js scan `app/**/route.ts`, `pages/api/**`, middleware matchers; Express list via a route-dump helper.
- `bash .agents/audit/scan.sh debugroutes https://example.com` requests known risky paths and expects 401, 403 or 404.
- Compare proxy router rules with the service list.

## Fix Recipes

- Add a script that dumps routes to Markdown and a CI check comparing it to the committed file.
- Group routes under `auth` middleware by default; keep a short explicit `public` group.
- Environment guards: register debug tooling only when `app()->environment('local')`.
- Traefik: `api.insecure=false`, dashboard behind an auth middleware and an IP allowlist, `exposedByDefault=false`.

## Verification

- Probe output shows no 200 for the risky path list.
- The generated inventory equals the committed one; a new unprotected route breaks CI.
- Proxy dashboard is unreachable from the public internet.

## Anti-Patterns & Traps

- Commenting out a route instead of removing it.
- Leaving `/docs` enabled "because the API is internal".
- Public `/metrics` that leaks internals and customer identifiers.

## Remediation Prompt

`prompts/remediation/17-endpoint-inventory.md`
