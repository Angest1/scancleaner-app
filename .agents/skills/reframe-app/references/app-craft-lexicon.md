# App Craft Lexicon

Read one section at a time: search for its `{#anchor}`. Values are starting points to record as constants and correct with measurements, not final answers.

| Anchor | Read it for |
|---|---|
| `#perceived-speed` | speed as the user feels it, UI fluidity |
| `#ux-clarity` | clear screens, states, forms and messages |
| `#resilience` | behaviour when something is slow, down or overloaded |
| `#distributed-correctness` | concurrency, consistency, progress guarantees |
| `#data-api` | data, API contracts, tenants, migrations |
| `#observability-security` | signals, logs, access and abuse |
| `#presets` | starting sets by product type |

**Stack notes.** They apply to every section:

| Concern | Next.js / React / TypeScript | Python / FastAPI | PostgreSQL / Redis | Rust |
|---|---|---|---|---|
| Boundary parsing | a schema (Zod, Valibot) in each route handler and server action; types alone do not exist at run time | Pydantic models for input and `response_model` for output | `CHECK`, `NOT NULL` and foreign keys as the last line | `serde` into domain types with private constructors |
| Timeouts | `AbortSignal.timeout(ms)` on `fetch` | explicit timeout on the HTTP client and on `asyncio.timeout` | `statement_timeout`, `lock_timeout` | `tokio::time::timeout`; dropping the future cancels it |
| Blocking work | long tasks block input: split them or use a worker | a blocking call inside `async def` stops the event loop: use `def`, a thread or a queue | long transactions hold locks and delay vacuum | `spawn_blocking` for CPU or blocking I/O |
| Conditional writes | send the version with the mutation, handle `409` | check the affected row count | `UPDATE ... WHERE id = $1 AND version = $2` | the same query, checking `rows_affected()` |
| Background jobs | do not depend on work after the response unless the platform guarantees it | Celery delivers at least once with late acknowledgement: tasks must be idempotent | `FOR UPDATE SKIP LOCKED` works as a queue; a Redis lock needs a TTL and an owner token | bounded channels give backpressure |

## Perceived performance and UI fluidity {#perceived-speed}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Perceived Latency** | the app feels slow even when the server is not | respond to input within `100 ms`, show progress after `1 s`, `LCP < 2.5s` at p75 | optimising the average on a fast laptop instead of p75 on real devices |
| **Optimistic UI (with Rollback)** | frequent actions wait for the network | apply within `100 ms`, keep the previous state, restore it with a reason on failure or after `timeoutMs = 5000` | using it for payments, permissions or anything that cannot be undone |
| **Skeleton Shimmers (Delayed Reveal)** | blank screens and flashing loaders | `skeletonDelayMs = 150`, then at least `300 ms` visible, same size as the content | a skeleton shaped unlike the content adds a layout shift |
| **Stale-While-Revalidate (SWR)** | screens reload data they already had | show cache, revalidate in background; `staleTime = 30-60 s` for lists | showing stale balances, stock or permissions as current |
| **Prefetching / Speculative Preloading** | navigation waits for code and data | on hover or visibility, at most `2-4` probable routes, off when data saver is on | prefetching everything competes with the current page; prefetching a URL with side effects |
| **Streaming & Suspense Boundaries** | one slow query blocks the whole page | shell first, one boundary per independent block, `3-5` per page | a boundary per component produces a cascade of pops |
| **Debounce vs. Throttle** | too many calls while typing or scrolling | debounce search `250-300 ms`; throttle scroll or resize to `100 ms` or one frame | debouncing without cancelling: an old response overwrites a new one |
| **List Virtualization / Windowing** | long lists freeze the page | above about `100-200` rows, overscan `5-10` | browser search, screen readers and variable heights break if not planned |
| **Layout Shift Prevention (CLS < 0.1)** | content moves while the user reads or taps | `CLS < 0.1` at p75; `width` and `height` or `aspect-ratio` on media, reserved space for late blocks | fonts without adjusted fallback metrics, banners injected at the top |
| **Interaction to Next Paint (INP < 200ms) & Main-Thread Yielding** | taps and keys respond late | `INP < 200ms` at p75; split tasks over `50 ms`, yield after the visual update | moving work to a promise: microtasks still block painting |

## Interface clarity and information architecture {#ux-clarity}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Progressive Disclosure** | everything appears at once | `5-7` primary items, detail within `1-2` actions | hiding what is needed to decide now, or a frequent action |
| **Information Scent** | the user does not know where to click | labels name the result; the target page repeats the words of the link in its `h1` | generic labels: "More", "Manage", "Options" |
| **Affordances & Signifiers** | it is not clear what can be used | every control has rest, hover, focus, active and disabled: `5` states | hover as the only signal: it does not exist on touch screens |
| **Four UI States (Empty / Loading / Error / Partial)** | only the happy path is designed | `4` states per data view; empty offers the first action, partial names what is missing | showing "no results" when the request failed |
| **Hick's Law & Choice Architecture** | too many options delay the decision | `1` primary action per view, a safe default, groups of up to `7` | removing options experts need instead of grouping them |
| **Fitts's Law & Touch Targets (>= 44px)** | small or distant targets cause errors | hit area `>= 44x44px`, `8px` between targets, main action near the thumb | enlarging the icon instead of the hit area |
| **Inline Validation & Forgiving Inputs** | errors appear only after submitting | validate on `blur`, clear on `input`; accept spaces, dashes and pasted formats and normalise them | marking a field as wrong while the user is still typing |
| **Undo over Confirm Dialogs** | confirmations are accepted without reading | apply and offer undo for `5-10 s` | for irreversible actions (payments, purges, sent mail) a specific confirmation is still required |
| **Actionable Error Micro-copy** | errors do not say what to do | `3` parts: what happened, what was kept, what to do next; add a reference code | exposing stack traces, or revealing whether an account exists |
| **Reduced Motion & Purposeful Transitions** | motion distracts or causes dizziness | `150-250 ms` for state changes; honour `prefers-reduced-motion` | animating layout properties, or delaying the content behind the animation |

## Resilience and fault tolerance {#resilience}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Graceful Degradation** | one failed part takes down the whole | classify each dependency as `critical` or `optional`; optional ones have a fallback | degrading silently: say what is missing or old |
| **Timeouts & Deadlines** | requests wait forever and exhaust the pool | connect `1-2 s`, `timeoutMs = 5000` in total, pass the remaining deadline to each hop | an inner timeout longer than the outer one: work continues for nobody |
| **Circuit Breaker** | a failing service is still called | open at `50%` errors over at least `20` calls, probe after `30 s` | counting `4xx` responses as failures of the service |
| **Bulkhead Isolation** | one slow dependency uses every worker | own pool or semaphore per dependency, `10-20` concurrent calls | sharing the database pool between web and background jobs |
| **Exponential Backoff with Full Jitter** | clients retry together and prevent recovery | `sleep = random(0, min(cap, base * 2^n))`, base `200 ms`, cap `20 s`, `3-5` attempts | retrying validation errors, or ignoring `Retry-After` |
| **Rate Limiting & Backpressure** | load beyond capacity slows everyone | token bucket per user or key, `429` with `Retry-After`; queues with a maximum size | an unbounded queue hides the problem until memory runs out |
| **Idempotency Keys** | a retry charges or creates twice | `idempotencyKey = required` on `POST` with effects; unique per tenant, stored response for `24 h` | saving the key after the effect: it must be reserved in the same transaction |
| **Retry Budgets & Dead-Letter Queue (DLQ)** | retries multiply load and poison messages block the queue | retries up to `10%` of traffic; to the DLQ after `5` attempts, with an alert | retrying in every layer multiplies: 3 layers of 3 attempts are 27 calls |
| **Stale Cache Fallback** | the source is down and the screen is empty | serve the last good value for up to `24 h`, with its date visible | using it for authorization or prices that will be charged |
| **Feature Flags & Kill Switches** | turning something off needs a deploy | off within `1 min`, safe value if the flag service fails, removal date per flag | old flags that nobody removes multiply the paths to test |

## Correctness, concurrency and formal logic {#distributed-correctness}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Liveness (Progress Guarantee)** | processes that stay "pending" forever | every non-terminal state has a deadline and a way out: `pending > 15 min` goes to `failed` or is retried | a sweeper that depends on the same worker that hung |
| **Safety vs. Liveness** | it is not clear what must be preserved on failure | write both: `safety: never charge twice`, `liveness: every order ends` | giving up safety to unblock: retrying a charge with unknown result |
| **Deadlock Freedom** | transactions block each other | take locks in one global order (`ORDER BY id`), `lock_timeout = 3 s`, retry the victim | calling an external API while holding a lock |
| **Linearizability vs. Eventual Consistency** | nobody decided how fresh each datum must be | declare per datum: `linearizable` for balance, stock and permissions; `eventual <= 5 s` for counters and search | deciding a write from a replica or cache |
| **Read-Your-Writes Consistency** | the user saves and sees the old value | after a write, read from the primary for `5-10 s` or return the new resource in the response | invalidating the browser cache but reading from a delayed replica |
| **Optimistic Concurrency Control (OCC / Version Check / CAS)** | the last save silently erases another user's | `version` column checked in the `UPDATE`; `0` rows is `409` with both values | reading the version again just before writing: it cancels the check |
| **Transactional Outbox Pattern** | the row is saved but the event is lost, or the reverse | write the event in the same transaction; a relay publishes it every `1-5 s` | assuming exactly-once delivery: consumers must be idempotent |
| **Saga / Compensating Transactions** | a process across services fails halfway | each step has an idempotent compensation and the state is persisted before each call: `pending`, `done`, `compensated` | compensation is not a rollback: an email cannot be unsent; put irreversible steps last |
| **Vacuously True (Empty-Set Logic Guards)** | an empty list passes a check meant to protect | `[].every(...) === true`, also `all([])` in Python and `iter().all()` in Rust: require `length > 0` first | an unconfigured permission list grants access to everyone |

## Data, API and multi-tenant design {#data-api}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Parse, Don't Validate (Boundary Schemas)** | unverified data travels inside the system | turn input into a domain type at the boundary, with `max` on every string, list and number | validating and then using the original object |
| **Cursor vs. Offset Pagination** | deep pages are slow, and rows repeat or vanish | `cursorPaginationLimit = 50`, maximum `100`, order by `(created_at, id)` with an index | a cursor on a non-unique column skips rows; offset is fine for small, stable tables |
| **N+1 Query Elimination** | a list runs one query per row | queries per request constant and `<= 10`, checked by a test that counts them | replacing it with one giant join that multiplies rows |
| **Over-fetching Control / Field Projections** | responses carry data nobody uses | explicit columns and response schema, `< 100 KB` per list | returning the ORM entity: a new sensitive column becomes public |
| **Multi-Tenant Isolation (RLS / Explicit Tenant Scope)** | one customer sees another's data | `tenant_id NOT NULL` on every table, taken from the session, never from the body; test with `2` tenants | in PostgreSQL the table owner skips RLS without `FORCE`; with pooled connections use `SET LOCAL` |
| **Soft Delete vs. Tombstones** | deletion loses history, or deleted rows come back on sync | `deleted_at` for recovery with a purge at `30-90 days`; a tombstone when replicas or offline clients sync | unique indexes and queries that forget the filter: use a partial index and one shared scope |
| **Expand-and-Contract (Zero-Downtime Migrations)** | a schema change breaks the running version | `4` deploys: add, write both and backfill in batches of `1000-5000`, read new, remove old | renaming in one step; creating an index without `CONCURRENTLY` on a large table |
| **Immutable Audit Trail** | nobody knows who changed what | append only: actor, tenant, action, before, after and time, in the same transaction; `no UPDATE or DELETE` grant | storing secrets or full personal data in the before and after |

## Observability and security by default {#observability-security}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Golden Signals (Latency p95/p99, Traffic, Errors, Saturation)** | problems are reported by customers | `p95LatencyTargetMs = 300` for reads; alert on symptoms sustained for `5 min` | averages, or mixing the latency of errors with that of successes |
| **Structured Logging & Correlation IDs** | a request cannot be followed between services | JSON with `request_id`, tenant, route, duration and result; pass `traceparent` to jobs too | unbounded values as metric labels raise cost sharply |
| **SLO & Error Budgets** | it is not clear when to stop and stabilise | `99.9%` over `30 days` leaves `43 min`; freeze risky changes when it runs out | promising `99.99%` over a dependency that offers less |
| **Fail-Closed Authorization** | an error in the check grants access | default `deny`; an error, timeout or missing rule is `403` | checking only in the interface or only in the middleware, not next to the data |
| **Least Privilege & Defense in Depth** | one leaked credential opens everything | one role per service, no `superuser`, credentials rotated at `90 days` | the migration role used by the application |
| **PII Minimization & Secret Redaction** | personal data ends in logs, URLs and analytics | allowlist of fields that may be logged; `0` personal data in query strings | redacting by blocklist: each new field leaks until someone adds it |
| **Abuse / Bot Controls (WAF, Rate Limits, CSP)** | public forms and login are attacked | login `5/min` per account and IP, public forms `5-10/hour` per IP; CSP with nonce, first in `report-only` | limiting only by IP: it punishes offices and does not stop distributed attacks |

## Presets by product type {#presets}

Start from the closest preset, then drop what the current scale does not need. Every technique in bold is defined in the sections above under the same name.

### Preset A — `SaaS B2B / Multi-Tenant ERP & Dashboards`

Complex panels, forms and permissions, mobile first.

#### Core Craft

- **Progressive Disclosure** with **Information Scent**: `5-7` primary items per view and navigation that names results.
- **Optimistic UI (with Rollback)**: frequent reversible actions, with undo for `5 s`.
- **Skeleton Shimmers (Delayed Reveal)**: `skeletonDelayMs = 150`; no blocking spinners or pulsing dots.
- **Four UI States (Empty / Loading / Error / Partial)**: explicit in every data view.
- **Cursor vs. Offset Pagination** with **List Virtualization / Windowing**: cursor, `limit = 50`, virtualised above `100` rows.
- **Read-Your-Writes Consistency**: the mutation returns the saved resource.

#### Architecture and Data Guardrails

- **Multi-Tenant Isolation (RLS / Explicit Tenant Scope)**: mandatory in every query, tested with `2` tenants.
- **Optimistic Concurrency Control (OCC / Version Check / CAS)**: concurrent edits answer `409`, never overwrite.
- **Idempotency Keys**: required for charges, invoices and receipts.
- **Fail-Closed Authorization** with **Vacuously True (Empty-Set Logic Guards)**: an empty list of roles or permissions denies.

#### Anti-Patterns

- Nested cards without need and redundant badges.
- `OFFSET` pagination over millions of rows.
- N+1 queries in lists.
- Letting `requiredPermissions.every(...)` pass when the array is empty.

### Preset B — `Landing Pages Comerciales & Conversión (Web / PWA)`

Commercial landing pages: extreme speed, quote forms and handoff to WhatsApp or contact.

#### Core Craft

- **Perceived Latency**: `LCP < 2.5s` and `INP < 200ms` at p75 on mobile.
- **Layout Shift Prevention (CLS < 0.1)**: dimensions on every image and adjusted font fallbacks.
- **Information Scent**: `1` main call to action, with the same words up to the contact message.
- **Progressive Disclosure**: quote form in `2-4` steps, with contact data last.
- **Inline Validation & Forgiving Inputs**: phone and tax identifiers accepted in any common format.
- **Graceful Degradation**: content, call to action and form work on slow 3G and without secondary JavaScript.

#### Architecture and Data Guardrails

- **Fitts's Law & Touch Targets (>= 44px)**: every control on mobile.
- **Prefetching / Speculative Preloading**: only `1-2` critical routes.
- **Abuse / Bot Controls (WAF, Rate Limits, CSP)** with **Rate Limiting & Backpressure**: forms and webhooks, `5-10/hour` per IP.
- **PII Minimization & Secret Redaction**: no personal data in links or analytics.

#### Anti-Patterns

- Blocking the first render with heavy bundles.
- Layout jumps from images or fonts without dimensions.
- Forms of 12 fields without steps or early validation.
- Depending on external APIs without timeout or fallback.

### Preset C — `Plataformas Real-Time, Scanners, Telemetría & APIs Resilientes`

Real-time platforms: queues, workers, maps and concurrent ingestion.

#### Core Craft

- **Graceful Degradation** with **Stale Cache Fallback**: last good value with its date visible.
- **Rate Limiting & Backpressure**: bounded queues, `429` with `Retry-After`.
- **Timeouts & Deadlines**: every network hop, `timeoutMs = 5000` in total.
- **Circuit Breaker** with **Bulkhead Isolation**: one per unstable external service, `10` concurrent calls.
- **Exponential Backoff with Full Jitter**: base `200 ms`, cap `20 s`, `5` attempts.
- **Streaming & Suspense Boundaries**: incremental live updates, grouped every `100-250 ms`.

#### Architecture and Data Guardrails

- **Transactional Outbox Pattern** with **Idempotency Keys**: workers and queues such as Celery with Redis.
- **Liveness (Progress Guarantee)** with **Deadlock Freedom**: a TTL on every lock and a guaranteed terminal state.
- **Golden Signals (Latency p95/p99, Traffic, Errors, Saturation)** with **Structured Logging & Correlation IDs**: include queue age and depth.
- **Parse, Don't Validate (Boundary Schemas)**: webhooks and external ingestion.
- **Retry Budgets & Dead-Letter Queue (DLQ)**: to the DLQ after `5` attempts, with an alert.

#### Anti-Patterns

- Outgoing HTTP calls without timeout.
- Simultaneous retries without jitter (thundering herd).
- Queues without backpressure or DLQ.
- Blocking the event loop or worker while waiting for third parties.
