---
name: rate-limiting
description: Apply rate limiting to every endpoint, stricter on authentication routes (at most 5 attempts per 15 minutes), with correct client IP behind proxies, atomic counters, cost-based quotas and tests. Read before adding any route, login flow, OTP or expensive operation, or changing the reverse proxy.
metadata:
  kind: guardrail
  pack: security
---

# Rate Limiting Guardrail

## Purpose & Scope

Limits stop credential stuffing, enumeration, scraping, cost abuse and accidental overload. They must be applied everywhere by default, keyed correctly, enforced atomically and verified by tests. Behind Traefik or a CDN the most common failure is trusting a spoofable forwarded header or seeing only the proxy IP.

## Applies When

Any HTTP, WebSocket or SSE endpoint, queue-triggering action, email or SMS sender, or paid third-party call.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-02.1 | A default limiter applies to all routes automatically; adding a route cannot bypass it | H |
| SEC-02.2 | Auth routes (login, register, forgot, reset, OTP or 2FA verify, resend, magic link, OAuth callback) allow at most 5 attempts per 15 minutes per IP plus normalized identifier, with a wider per-IP and per-identifier backstop | C |
| SEC-02.3 | Verification codes are single-use, expire in 10 minutes or less and lock after 5 failures | H |
| SEC-02.4 | Responses use 429 with `Retry-After`; messages do not reveal whether the account exists | M |
| SEC-02.5 | Counters are atomic and shared across instances (Redis or database); the auth limiter fails closed when its store fails | H |
| SEC-02.6 | Client IP derives from trusted proxy configuration only; tests prove a forged `X-Forwarded-For` does not bypass the limit | H |
| SEC-02.7 | Expensive operations (route optimization, geocoding, exports, AI calls, email) have tiered or cost-based quotas per plan and per tenant, with burst allowance | H |
| SEC-02.8 | The edge enforces coarse limits and body-size and concurrency caps before the app (proxy middleware) | M |
| SEC-02.9 | Streaming endpoints cap concurrent connections per user and per tenant and enforce idle timeouts | M |
| SEC-02.10 | Limiter hits are logged without PII and alert on spikes | L |
| SEC-02.11 | Sign-up and free-trial abuse has per-IP limits and an escalation path (proof-of-work or captcha) | M |

## Detection

- `bash .agents/audit/scan.sh ratelimit` lists limiter usage and routes without one.
- Compare the route inventory against limiter assignments; flag every route without a tier.
- Check proxy configuration for trusted-proxy settings and the actual `REMOTE_ADDR` the app sees.

## Fix Recipes

- Laravel: `RateLimiter::for('auth', fn (Request $r) => [Limit::perMinutes(15, 5)->by($r->ip().'|'.Str::lower((string) $r->input('email'))), Limit::perMinutes(15, 30)->by($r->ip())]);` attach with `->middleware('throttle:auth')`; configure `TrustProxies` with the Traefik network CIDR; use the Redis store.
- Express: `express-rate-limit` with `rate-limit-redis`, `app.set('trust proxy', 1)` matching the real hop count.
- Next.js route handlers: shared helper using Redis `INCR` with `EXPIRE` (or an Upstash limiter) keyed by IP plus identifier; apply in middleware for default coverage.
- Traefik: `rateLimit` (average, burst), `inFlightReq`, and `buffering.maxRequestBodyBytes` middlewares on each router.

## Verification

- Automated test: 6 login attempts within 15 minutes return 429 on the sixth; a different IP and the same identifier is also throttled by the identifier backstop.
- Test with `X-Forwarded-For` spoofing from outside returns the same limiter bucket.
- Load script confirms the default limiter on a random unlisted route.

## Anti-Patterns & Traps

- Per-process in-memory limiters with several replicas.
- Limiting by IP only (shared NAT blocks real users; botnets bypass).
- Limiting only login while reset and OTP routes are open.
- Counting successful requests against the auth budget in a way that locks real users.

## Remediation Prompt

`prompts/remediation/07-rate-limiting.md`
