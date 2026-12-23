---
name: input-hardening
description: Validate and sanitize every input, reject oversized or malformed payloads, and block injection, SSRF, traversal and mass assignment. Read before adding or changing any endpoint, form, webhook, import, file handler or server-side fetch.
metadata:
  kind: guardrail
  pack: security
---

# Input Hardening Guardrail

## Purpose & Scope

All external input is hostile until validated at the server boundary. Sequence per the repository rules: validate, authorize, execute, persist, respond. This skill sets the bounds, the rejection behavior and the context-aware sanitization.

## Applies When

Request bodies, query strings, headers, cookies, uploads, webhook payloads, CSV or JSON imports, URLs fetched by the server, and values rendered into HTML, SQL, shell, logs or exports.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-03.1 | Every endpoint validates input against an explicit schema; unknown fields are rejected or dropped; mass assignment is blocked by allowlists | H |
| SEC-03.2 | Body size is capped at the proxy and the app (default 1 MB for JSON; larger only on named upload routes); oversize returns 413 | H |
| SEC-03.3 | Strings, arrays, numbers, nesting depth and pagination sizes have maximums; routes cap domain counts (for example waypoints per route) | H |
| SEC-03.4 | Wrong content type returns 415 and invalid JSON returns 400, never 500; error bodies use one shape without internals | M |
| SEC-03.5 | SQL uses parameterized queries or ORM bindings only; no string concatenation into queries or shell commands | C |
| SEC-03.6 | Output is encoded for its context; HTML from users passes an allowlist sanitizer; `dangerouslySetInnerHTML`, `{!! !!}` and `v-html` never receive raw user data | H |
| SEC-03.7 | Server-side fetches of user-supplied URLs use host allowlists and block private, loopback, link-local and metadata addresses, including after redirects and DNS resolution | H |
| SEC-03.8 | File names and paths from users never reach the filesystem or storage keys; traversal sequences are rejected | H |
| SEC-03.9 | Redirect targets are allowlisted; no open redirect through `next`, `returnTo` or `url` parameters | M |
| SEC-03.10 | Exports neutralize spreadsheet formula prefixes (`=`, `+`, `-`, `@`); log writes strip line breaks | M |
| SEC-03.11 | No `eval`, no unsafe deserialization (`unserialize`, unsafe YAML or pickle) of user data; regexes on user input are reviewed for catastrophic backtracking | H |
| SEC-03.12 | Negative tests exist per endpoint: oversize, wrong type, deep nesting, null bytes, unknown fields | M |
| SEC-03.13 | A server-side headless browser that loads untrusted URLs checks every request it makes, not only the first URL: subresources, redirects, frames and workers are intercepted (for example CDP `Fetch.enable`), the application resolves the host itself and checks each resolved IP against private, loopback, link-local and metadata ranges (`169.254.169.254`, `fd00::/8`) before the request continues. The container or host network also blocks egress to those ranges, so one missed path is not enough | C |

## Detection

- Route inventory plus schema coverage: every handler has a schema (`rg` for validators next to each route).
- `rg -n "dangerouslySetInnerHTML|\{!!|v-html|innerHTML|eval\(|unserialize\(|exec\(|shell_exec|child_process"` to review dangerous sinks.
- Proxy and framework config for body limits; try a 5 MB body and a 10,000-element array.

## Fix Recipes

- Laravel: `FormRequest` classes with `max`, `array`, `max` on arrays, `prohibited` for unknown sensitive keys; `$request->validated()` only; `$fillable` explicit; Traefik `buffering` middleware for the global cap.
- Next.js or Node: Zod `.strict()` schemas, a `readJsonBody(req, { maxBytes })` helper that streams and aborts, a global error handler mapping parse errors to 400 and size errors to 413.
- Sanitizing rich text: DOMPurify (frontend) or HTMLPurifier (PHP) with a small allowlist; prefer plain text.
- SSRF: resolve the hostname, check the IP against deny ranges, connect to the checked IP, disable automatic redirects or re-check each hop.

## Verification

- Negative test suite passes: 413, 415, 400, 422 as designed, never 500.
- Static scan of dangerous sinks has each remaining use justified in a comment.
- A fuzz or property test sends random payloads to the highest-risk endpoints without crashes.

## Anti-Patterns & Traps

- Trusting client-side validation.
- Sanitizing on input instead of encoding on output for the right context.
- Validating a copy of the data and using the raw original.
- Size limits only in the framework while the proxy buffers unbounded bodies.

## Remediation Prompt

`prompts/remediation/10-input-payload.md`
