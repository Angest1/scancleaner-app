---
name: cache-realtime
description: Make caching and server-sent events safe - tenant-aware cache keys, no shared caching of personal data, cache poisoning defenses, stampede protection, SSE authentication, limits, heartbeats and cleanup. Read before adding a cache layer, CDN rules, Redis usage, SSE or other streaming endpoints.
metadata:
  kind: guardrail
  pack: security
---

# Cache and Realtime Safety Guardrail

## Purpose & Scope

Caches multiply mistakes: a wrong key serves one user's data to another, and a long-lived stream is an authenticated resource that can quietly exhaust the server. This skill defines safe keys, headers, limits and lifecycle for both.

## Applies When

HTTP caches, CDN rules, application caches (Redis), memoized provider responses (geocoding, routing), SSE, WebSockets, long polling.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-10.1 | Cache keys include every dimension the response varies on (tenant, user, locale, role); shared caches never store authenticated or personal responses (`Cache-Control: private, no-store`, correct `Vary`) | C |
| SEC-10.2 | Keys do not use unvalidated headers or raw query strings; tracking parameters are stripped; error responses are not cached for long | M |
| SEC-10.3 | Global caches hold non-personal data only, honor provider license limits (for example maximum cache duration for geocoding) and have TTLs, size caps and version-based invalidation | H |
| SEC-10.4 | Expensive cache fills use single-flight or locking to avoid stampedes; cache misses degrade gracefully | M |
| SEC-10.5 | Redis requires authentication, is not published to the internet, has `maxmemory` and an eviction policy, and uses per-app prefixes | H |
| SEC-10.6 | Personal data in caches is avoided or encrypted, has a TTL and is purged on account deletion | M |
| SEC-10.7 | SSE and streaming endpoints authenticate on connect with cookies or short-lived tokens (not long-lived tokens in query strings) and re-check authorization per channel and tenant | H |
| SEC-10.8 | Streams close when the token or session expires, with client reconnection using `Last-Event-ID` and jittered backoff | M |
| SEC-10.9 | Per-user, per-tenant and per-IP concurrent stream caps, idle timeouts and heartbeats (every 15 to 30 seconds) are enforced; slow consumers are dropped | H |
| SEC-10.10 | Disconnect handlers release listeners, timers and subscriptions; load tests confirm no leak | M |
| SEC-10.11 | Proxy settings allow streaming (buffering disabled, read timeouts above the heartbeat) and HTTP/2 is used to avoid per-origin connection limits | L |

## Detection

- `rg -n "Cache::|cache\(|redis|remember\(|revalidate|s-maxage|stale-while"`; list each cache and its key.
- Response header probe on authenticated endpoints through the CDN or proxy.
- Open 100 SSE connections with one user and observe the cap; kill the client abruptly and check server resources.

## Fix Recipes

- Key builder helper: `cacheKey(namespace, { tenantId, userId, params })` used everywhere; lint rule or review check to forbid ad hoc keys.
- Geocoding or routing cache: hash of normalized input plus dataset version; TTL below the provider limit; no per-user data in the value.
- SSE: authenticate with the session cookie; subscribe only to channels derived server-side from identity; send `: keep-alive` comments; emit a final event and close on logout.
- Traefik: `respondingTimeouts` and no buffering middleware on stream routers.

## Verification

- Test: user A's cached response is never returned to user B (same URL, different cookies).
- Test: SSE rejects unauthenticated and cross-tenant subscriptions; the 11th connection is refused when the cap is 10.
- Memory stays flat after 1,000 connect and disconnect cycles.

## Anti-Patterns & Traps

- Caching at the CDN by URL alone.
- Putting the access token in the SSE URL.
- Unbounded `Map` of connections in process memory.
- Caching provider responses longer than the provider's terms allow.

## Remediation Prompt

`prompts/remediation/21-cache-sse.md`
