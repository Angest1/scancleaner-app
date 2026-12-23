---
name: web-hardening
description: Configure security headers, CSP, CORS, cookie flags, TLS, error handling, cache directives and production source-map removal, and verify them with real requests. Read before changing the reverse proxy, framework config, CORS, CSP, cookies or build settings.
metadata:
  kind: guardrail
  pack: security
---

# Web Hardening Guardrail

## Purpose & Scope

Browser-enforced defenses are cheap and powerful when configured correctly and invisible when missing. This skill defines the header and transport baseline and how to verify it from outside.

## Applies When

Any web app or API served to browsers, reverse proxy or CDN changes, new third-party origins, new subdomains, build configuration changes.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-05.1 | HTTPS everywhere with HTTP redirect, TLS 1.2 or newer and `Strict-Transport-Security` (one year, `includeSubDomains`; preload when ready) | H |
| SEC-05.2 | `Content-Security-Policy` uses `default-src 'self'`, nonces or hashes for scripts, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`, `frame-ancestors 'none'`; third-party origins are listed explicitly | H |
| SEC-05.3 | `X-Content-Type-Options: nosniff`, `Referrer-Policy: strict-origin-when-cross-origin`, a restrictive `Permissions-Policy`, `Cross-Origin-Opener-Policy: same-origin` are set; `Server` and `X-Powered-By` are removed | M |
| SEC-05.4 | CORS uses an explicit origin allowlist, never `*` with credentials, never reflects arbitrary `Origin`, sets `Vary: Origin` and minimal methods and headers | H |
| SEC-05.5 | Cookies set `Secure`, `HttpOnly` (when script access is not needed) and `SameSite`; sensitive cookies use the `__Host-` prefix | H |
| SEC-05.6 | Production serves no source maps and no `sourceMappingURL` comments; maps for error tracking are uploaded privately and not hosted | H |
| SEC-05.7 | Production runs with debug off; error pages are generic, correctly coded and free of stack traces, paths and SQL | H |
| SEC-05.8 | Authenticated and personal responses send `Cache-Control: no-store` (or `private`); hashed static assets send long immutable caching | M |
| SEC-05.9 | Remaining third-party scripts use Subresource Integrity; no inline event handlers when CSP forbids them | M |
| SEC-05.10 | DNS and mail hygiene: CAA record, SPF, DKIM, DMARC, registrar account with MFA and domain lock | M |
| SEC-05.11 | A CSP report endpoint or report-only phase exists before enforcing on legacy pages | L |

## Detection

- `bash .agents/audit/scan.sh headers https://example.com` checks response headers.
- `bash .agents/audit/scan.sh sourcemaps` checks build output and configuration; request `/_next/static/chunks/*.map` style URLs on the live site.
- Compare results with an external grader (Mozilla Observatory, securityheaders.com) as a second opinion.

## Fix Recipes

- Traefik: a `headers` middleware with `stsSeconds`, `stsIncludeSubdomains`, `contentTypeNosniff`, `referrerPolicy`, `permissionsPolicy`, `customResponseHeaders` for CSP and COOP, and `customResponseHeaders` setting `Server` and `X-Powered-By` to empty values.
- Next.js: `headers()` in `next.config` for static headers and `middleware.ts` for per-request CSP nonces; keep `productionBrowserSourceMaps` false.
- Vite: `build.sourcemap: false`. Webpack: no `devtool` in production.
- Laravel: security-headers middleware or a maintained CSP package; `SESSION_SECURE_COOKIE=true`; `APP_DEBUG=false`.
- CORS: build the allowlist from environment variables per deployment; test with a hostile Origin.

## Verification

- The scanner and an external grader report no missing baseline headers.
- A hostile Origin receives no `Access-Control-Allow-Origin`.
- `curl -I` for `*.js.map` returns 404; the built output has no `.map` files in the served directory.
- Forced server error shows the branded generic page.

## Anti-Patterns & Traps

- CSP with `unsafe-inline` and `unsafe-eval` everywhere, which gives little protection.
- Setting headers in the app but overriding them at the CDN.
- Wildcard CORS "for development" left in production.
- Source maps served "for debugging" that expose original source.

## Remediation Prompt

`prompts/remediation/14-web-hardening.md`
