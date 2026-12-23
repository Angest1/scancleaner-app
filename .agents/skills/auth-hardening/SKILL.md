---
name: auth-hardening
description: Harden authentication and sessions - password storage, JWT or session design, refresh rotation, MFA and email codes, Google OAuth, reset and verification tokens, share links, RBAC and admin separation. Read before touching login, tokens, sessions, roles, OAuth or share-link features.
metadata:
  kind: guardrail
  pack: security
---

# Auth Hardening Guardrail

## Purpose & Scope

Authentication failures are the highest-impact class of defects. This skill extends `security-review` with concrete token, session and recovery rules. Rate limiting for these routes is owned by `rate-limiting`.

## Applies When

Login, registration, social login, password reset, email verification, MFA, API tokens, refresh tokens, session cookies, roles and permissions, short codes or share links.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-04.1 | Passwords use Argon2id or bcrypt (cost 12 or more), have a 12-character minimum, are checked against known-breached lists and are never logged or truncated | H |
| SEC-04.2 | JWTs pin the algorithm (no `none`), validate `iss`, `aud`, `exp`, `nbf`, use access lifetimes of 15 minutes or less and rotate refresh tokens with reuse detection and hashed storage | C |
| SEC-04.3 | Browser tokens live in `HttpOnly; Secure; SameSite` cookies (prefer the `__Host-` prefix); never in localStorage; CSRF defenses apply to cookie-authenticated writes | H |
| SEC-04.4 | Login, register and reset return identical responses and comparable timing for existing and unknown accounts | M |
| SEC-04.5 | MFA or email codes are random, hashed, single-use, expire within 10 minutes and are attempt-capped; MFA is mandatory for admin roles | H |
| SEC-04.6 | Google OAuth uses `state` and PKCE, validates `id_token` (`aud`, `iss`, `exp`, `email_verified`), matches redirect URIs exactly and links to an existing account only on a verified email | H |
| SEC-04.7 | Reset and verification tokens have at least 128 bits of entropy, are hashed at rest, single-use, expire within 60 minutes and invalidate sessions on use | H |
| SEC-04.8 | Session identifiers rotate on login and privilege change; idle and absolute timeouts exist; users can sign out everywhere | M |
| SEC-04.9 | Authorization is enforced server-side per request (policies or guards), deny by default; admin routes use a separate guard | C |
| SEC-04.10 | Short codes and share links are high entropy or tightly attempt-limited, expire quickly, are revocable and scoped to one resource (tracking sessions, invitations) | H |
| SEC-04.11 | Paid-feature entitlements are checked on the server for every protected action, not only hidden in the UI | H |
| SEC-04.12 | Users receive security notifications for new sign-ins, password changes and MFA changes | L |
| SEC-04.13 | Admin accounts see only the data their role requires; where the product forbids admin access to tenant data, tests prove it | H |
| SEC-04.14 | An administrator account seeded from configuration (`ADMIN_PASSWORD` and similar) comes with a way to change and recover its password (a console form that asks for the current one, or an operator command) that ends the other sessions, because the seed runs only when the account does not exist and editing the variable later changes nothing. The documentation says so, and the seeded password is changed at first login or removed from the environment file | H |

## Detection

- Read the auth middleware, token issuing and verification code, cookie settings and OAuth callback.
- `rg -n "localStorage.*(token|jwt)|alg.*none|verify.*false|HS256"` to review token handling.
- Use the route inventory to list admin and role-gated routes and confirm each has a guard test.

## Fix Recipes

- Laravel: `Password::min(12)->uncompromised()`, `Hash::driver('argon2id')`, Sanctum or sessions with `SESSION_SECURE_COOKIE=true`, `same_site=lax`, `http_only=true`; policies for every model.
- Node: `jose` for verification with a fixed algorithm list; refresh tokens stored as SHA-256 hashes with a `family_id` to detect reuse.
- Email codes: generate with a CSPRNG, store `hash(code)`, compare in constant time, delete on success.
- Share codes: 8+ characters from a 32-character alphabet, 15 to 60 minute expiry, rate-limited verification, revoke on session end.

## Verification

- Tests: expired, tampered, wrong-audience and `alg: none` tokens are rejected; refresh reuse revokes the family.
- Test: a normal user receives 403 on every admin route; an admin cannot read tenant app data when forbidden.
- Test: reset token cannot be reused; sessions die after password change.

## Anti-Patterns & Traps

- Long-lived JWTs with no revocation.
- Linking social accounts by unverified email (account takeover).
- Six-digit codes without attempt caps.
- Role checks only in the frontend router.
- A seeded administrator whose password can only be changed by editing the database.

## Remediation Prompt

`prompts/remediation/15-auth-session.md`
