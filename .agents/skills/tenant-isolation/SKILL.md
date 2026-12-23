---
name: tenant-isolation
description: Enforce multi-tenant data isolation with PostgreSQL row level security plus application scoping, safe tenant context under connection pooling, admin separation and cross-tenant tests. Read before adding tables, queries, caches, queues, search or storage in a multi-tenant system.
metadata:
  kind: guardrail
  pack: security
---

# Tenant Isolation Guardrail

## Purpose & Scope

One missing filter leaks one customer's data to another. Defense in depth means database-enforced rules (RLS), application scoping, namespaced caches and storage, and tests that try to cross boundaries.

## Applies When

Multi-tenant SaaS, per-user private data, admin dashboards, background jobs, caches, search indexes, file storage, realtime channels.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-06.1 | Every tenant-owned table has a non-null `tenant_id`, an index and a foreign key; RLS is enabled and forced with `USING` and `WITH CHECK` policies | C |
| SEC-06.2 | The application connects as a role that does not own the tables, is not a superuser and lacks `BYPASSRLS`; migrations use a separate role | C |
| SEC-06.3 | Tenant context is set per transaction (`SET LOCAL`) and never at session level on pooled connections; tests prove no leakage after pool reuse | C |
| SEC-06.4 | Application-layer scoping (global scopes or repository filters) duplicates RLS, and IDOR tests prove user A cannot read or write user B's objects | H |
| SEC-06.5 | Views use `security_invoker` where supported; `SECURITY DEFINER` functions fix `search_path`; materialized views and exports respect tenancy | H |
| SEC-06.6 | Admin and support access is aggregate-only or break-glass: audited, time-boxed, and visible to the tenant; the policy in the product spec is enforced by tests | H |
| SEC-06.7 | Cache keys, queue payloads, search indexes, storage prefixes and realtime channels include the tenant namespace; jobs carry and restore tenant context | H |
| SEC-06.8 | CI runs a cross-tenant test matrix over every resource and verb | H |
| SEC-06.9 | Tenant export and deletion operate by tenant id across database, storage, caches and indexes | M |

## Detection

- List tables and check `relrowsecurity` and `relforcerowsecurity`; list policies; list roles and attributes.
- Grep for raw queries and `withoutGlobalScopes` or equivalents; review each.
- Check pooler mode (transaction pooling makes session-level settings unsafe).

## Fix Recipes

```sql
ALTER TABLE shifts ENABLE ROW LEVEL SECURITY;
ALTER TABLE shifts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON shifts
  USING (tenant_id = current_setting('app.tenant_id', true)::uuid)
  WITH CHECK (tenant_id = current_setting('app.tenant_id', true)::uuid);
```

- Laravel: a middleware opens a transaction and runs `DB::statement("SELECT set_config('app.tenant_id', ?, true)", [$tenantId])`, so the setting is transaction-local; apply the same in queued jobs.
- Node: wrap each request in a transaction helper that sets the config before queries.
- Admin metrics: use dedicated views or functions that return aggregates only, granted to the admin role.

## Verification

- Test: with tenant A context, selecting tenant B rows returns zero; inserting a row with tenant B fails.
- Test: two sequential requests on one pooled connection do not share context.
- Test: admin role cannot select tenant application tables.

## Anti-Patterns & Traps

- RLS enabled but the app role owns the table (policies silently bypassed unless forced).
- Setting the tenant once per connection under a transaction pooler.
- Trusting a `tenant_id` from the request body.
- Cache keys without tenant, or a global cache of per-tenant results.

## Remediation Prompt

`prompts/remediation/16-tenant-isolation.md`
