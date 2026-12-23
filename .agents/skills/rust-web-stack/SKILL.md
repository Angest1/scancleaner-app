---
name: rust-web-stack
description: Run a server-rendered Rust web stack (Axum, sqlx on SQLite, Askama, Alpine.js and htmx, headless Chromium) without the traps that cost real time - Cargo feature unification breaking dependencies, SQLite table rebuilds that cascade-delete child rows, offline query metadata, money without floats, strict CSP with no inline code, Chromium in hardened containers, timeouts and deterministic builds. Read before adding a crate feature, writing a migration, adding a template or script, or containerizing a Rust web service.
metadata:
  kind: guardrail
  pack: ops
---

# Rust Web Stack Guardrail

## Purpose & Scope

Rust catches most errors at compile time, but the costly failures in this stack happen outside the type checker. A workspace-wide feature flips a dependency's behavior and a browser call hangs forever. A migration that rebuilds a SQLite table silently deletes the child rows. A build fails in CI because the offline query cache is stale. A template adds one inline script and the strict CSP blocks it. Chromium refuses to start as an unprivileged container user. This skill fixes those, learned from a production build.

## Applies When

A Rust service uses Axum or another Tokio web framework, sqlx (above all with SQLite), Askama or another compiled template engine, Alpine.js or htmx in the browser, or drives headless Chromium (`chromiumoxide` or similar).

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-05.1 | Cargo unifies features across the workspace: a feature added for one crate (for example `serde_json/arbitrary_precision` or `rust_decimal/serde-with-arbitrary-precision`) is checked against every crate that shares the dependency, with the full test suite and one real end-to-end run of the browser or network crates | H |
| OPS-05.2 | `serde_json` `arbitrary_precision` stays off in workspaces that use `chromiumoxide`: it breaks CDP event deserialization and `new_page` waits forever. Decimal precision in JSON is kept by serializing as a string | H |
| OPS-05.3 | SQLite migrations do not rebuild a parent table with `DROP TABLE` while foreign keys are on. In a migration transaction `PRAGMA foreign_keys` cannot change, and the drop runs an implicit delete that cascades to the children. Use `ALTER TABLE`, or a `-- no-transaction` migration with `foreign_keys = OFF` and a final `PRAGMA foreign_key_check`, tested on seeded data | C |
| OPS-05.4 | SQLite runs in WAL mode with `busy_timeout`, `foreign_keys = ON` and one writer pool. Backups use the online backup API or `VACUUM INTO`, never a file copy of a live database | H |
| OPS-05.5 | sqlx compile-time queries keep `.sqlx/` offline metadata committed and refreshed in the same change as the query (`cargo sqlx prepare --workspace`). CI and container builds set `SQLX_OFFLINE=true` | M |
| OPS-05.6 | Money is an integer of minor units (`i64`) at rest and `rust_decimal::Decimal` in calculations, rounded once, where the amount is shown. `f64` never touches money | H |
| OPS-05.7 | Templates contain no inline `<script>`, `<style>`, `style=` or `on*=` attributes, so the CSP can stay `script-src 'self'; style-src 'self'`. A test renders every public page and fails on inline code | H |
| OPS-05.8 | Alpine.js uses its CSP build (`@alpinejs/csp`, components registered with `Alpine.data`, no inline expressions that need `eval`). htmx and Alpine are vendored with version and SHA-256 recorded, never loaded from a CDN in production | H |
| OPS-05.9 | htmx endpoints return fragments only to requests carrying `HX-Request` and keep CSRF protection on every state-changing request. Full-page fallbacks work without JavaScript | M |
| OPS-05.10 | Askama templates escape by default. `|safe` is used only on HTML produced by a vetted sanitizer (for example Markdown rendered with raw HTML disabled), and each use is commented with its source | H |
| OPS-05.11 | Every browser, network and database operation has an explicit timeout (`tokio::time::timeout` or the client's own), and long jobs are bounded by a semaphore and a total deadline | H |
| OPS-05.12 | Headless Chromium in a container runs as an unprivileged user. If the kernel or runtime gives no usable sandbox, `--no-sandbox` is passed only through deployment configuration, compensated with `cap_drop: ALL`, `no-new-privileges`, a read-only root filesystem, resource limits and an ADR | H |
| OPS-05.13 | Browser path discovery is configuration (`CHROME_PATH` or similar), not hard-coded per operating system, so the same binary runs on a developer machine and in Linux containers | M |
| OPS-05.14 | Workspace checks run on the whole workspace: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`, with no `#[allow]` added to silence a lint without a comment | M |
| OPS-05.15 | Container images are multi-stage (build on the toolchain image, run on a slim image with only runtime libraries), with a locked `Cargo.lock`, `--locked` builds and the crate cache as a build cache mount, not a layer | M |
| OPS-05.16 | Static assets are served from disk by the web server with long cache headers on fingerprinted or versioned paths and `no-cache` on HTML. Security headers (CSP, `X-Content-Type-Options`, `Referrer-Policy`, `frame-ancestors`) come from one middleware | M |
| OPS-05.17 | Background jobs that mark rows as in progress (`pendiente`, `running`) recover them at startup: rows left in progress by a previous process are marked failed or requeued with a reason, so a restart never leaves a job "in progress" forever. Pages that poll such a row stop polling once it leaves the in-progress state | M |
| OPS-05.18 | SQLite read performance over large tables is checked with `EXPLAIN QUERY PLAN` before adding cache: covering indexes for the dashboard's group-bys come first, then `mmap_size` (shared across connections) rather than a bigger per-connection page cache, whose memory multiplies by the pool size | M |

## Detection

- `cargo tree -e features -i serde_json | grep arbitrary` and the same for `rust_decimal`.
- `grep -rn "DROP TABLE" migrations/`, then check whether the dropped table has children with `ON DELETE CASCADE`.
- `cargo sqlx prepare --workspace --check` (fails if `.sqlx/` is stale).
- `grep -rnE "<script>|<style|style=\"|on[a-z]+=\"" templates/` (excluding `<script src=`).
- `grep -rn "f64" src/ | grep -iE "price|amount|monto|total|clp"`.
- `grep -rn "|safe" templates/`.
- Search for calls to the browser, HTTP or database without a surrounding timeout.

## Fix Recipes

- Feature unification: move the feature behind a crate-local wrapper type (`#[serde(with = "rust_decimal::serde::str")]`) instead of enabling it workspace-wide.
- Table rebuild without cascades:

```sql
-- no-transaction
PRAGMA foreign_keys = OFF;
BEGIN;
CREATE TABLE cotizacion_new (...);
INSERT INTO cotizacion_new SELECT ... FROM cotizacion;
DROP TABLE cotizacion;
ALTER TABLE cotizacion_new RENAME TO cotizacion;
COMMIT;
PRAGMA foreign_key_check;
PRAGMA foreign_keys = ON;
```

- Inline-code test: render each public route with the router in a test, then assert that no `<script>` lacks `src`, and that the page has no `<style>` tag, no `style=` attribute and no `on…=` attribute.
- Chromium in a container (Debian): pass extra flags through `/etc/chromium.d/` or an environment variable read by the wrapper, set only in the compose file. Never bake `--no-sandbox` into the image default.

## Verification

- A test that rebuilds a parent table on seeded data proves that the child row counts are unchanged.
- The full workspace checks pass, and `SQLX_OFFLINE=true cargo build` succeeds in a clean container.
- The inline-code test covers every public template.
- One real scan or browser run completes end to end after any dependency or feature change.

## Anti-Patterns & Traps

- Enabling a serde feature in the workspace root "for one crate".
- Trusting that `PRAGMA foreign_keys = OFF` inside a sqlx migration took effect (it did not).
- Copying `app.db` while the server runs and calling it a backup.
- `f64` "just for the preview".
- One `onclick=` "just this once", and the CSP gets relaxed to `'unsafe-inline'`.
- `--no-sandbox` in the Dockerfile `CMD`.

## Remediation Prompt

`prompts/remediation/50-rust-web-stack.md`
