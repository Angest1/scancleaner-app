---
name: secrets-hygiene
description: Find and eliminate hardcoded API keys, tokens and passwords, move configuration to environment variables or secret stores, keep secrets out of git, frontend bundles, images and APKs, and rotate anything exposed. Read before touching configuration, CI, Docker, env files or client-side config.
metadata:
  kind: guardrail
  pack: security
---

# Secrets Hygiene Guardrail

## Purpose & Scope

A secret that was committed, bundled or logged is compromised. Deleting it from the latest commit is not the fix; rotation is. This skill covers detection in the working tree and git history, safe configuration, and exposure through frontends, containers and mobile apps.

## Applies When

Always. Especially: new integrations (MercadoPago, LocationIQ, email, OAuth), CI changes, Dockerfiles, `.env` handling, frontend config, Android build config.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-01.1 | No credential, token, private key or connection string with a password appears in tracked files | C |
| SEC-01.2 | Git history is scanned; any secret ever committed is rotated first, then removed from history if the repository is shared | C |
| SEC-01.3 | Secrets load from environment or a secret store; `.env*` is ignored by git and Docker; `.env.example` holds placeholders only | H |
| SEC-01.4 | Configuration is validated at boot and the process fails fast when a required secret is missing or still a placeholder | M |
| SEC-01.5 | Client bundles contain no secrets: only deliberately public values use `NEXT_PUBLIC_`, `VITE_`, `REACT_APP_` or `EXPO_PUBLIC_` prefixes; built output is scanned | C |
| SEC-01.6 | Public keys that must ship to clients (map tokens, publishable keys) are restricted by domain or referrer and quota | M |
| SEC-01.7 | Laravel: `env()` is used only inside `config/*.php`; production runs `config:cache` and `APP_DEBUG=false` | M |
| SEC-01.8 | Docker images carry no secrets in `ENV`, `ARG`, copied files or layers; compose uses secrets or an out-of-repo env file | H |
| SEC-01.9 | CI runs secret scanning and a pre-commit hook; push protection is enabled on the host | H |
| SEC-01.10 | Android: no keys in `BuildConfig`, resources or assets; signing material and `local.properties` stay out of git | H |
| SEC-01.11 | Signing, webhook and encryption keys are random (at least 256 bits), per environment, and have a documented rotation procedure | M |
| SEC-01.12 | Debug endpoints, `phpinfo`, env dumps and verbose error pages that print configuration do not exist in production | H |

## Detection

- `bash .agents/audit/scan.sh secrets` (working tree) and `bash .agents/audit/scan.sh secrets --history` (git history, bounded).
- `bash .agents/audit/scan.sh envleak` for env handling and public-prefix mistakes.
- If available, prefer dedicated tools: `gitleaks detect`, `trufflehog git file://.`.
- Built output: search `.next/static`, `dist`, `build`, and the unpacked APK for the secret patterns.
- Images: `docker history --no-trunc IMAGE` and inspect build args.

## Fix Recipes

- Create `.env.example` listing every variable with a placeholder and a one-line purpose; add `.env`, `.env.*` (except example) to `.gitignore` and `.dockerignore`.
- Boot validation: Node with Zod parsing `process.env`; Laravel with a service provider asserting `config('services.x.key')` is non-empty in production.
- Move any server-only call behind a server route; the browser calls your API, not the vendor with a private key.
- Rotation order: create new secret, deploy it, verify, revoke old secret, then clean history if needed (`git filter-repo`), then force-push with team coordination.
- Pre-commit: a `gitleaks` hook; CI: gitleaks action on every push.

## Verification

- Scanners report zero findings or only documented false positives in an allowlist file.
- `git grep` for the rotated values returns nothing; the old credentials are revoked at the provider (human action).
- Production boot with a missing secret fails with a clear message.

## Anti-Patterns & Traps

- Committing `.env` "temporarily".
- Treating a public repository leak as fixed after deleting the file.
- `NEXT_PUBLIC_API_SECRET`: the prefix publishes it.
- Secrets in `docker-compose.yml` committed to the repository.
- Testing keys left in tests that are really production keys.

## Remediation Prompt

`prompts/remediation/08-secrets-scan.md` and `prompts/remediation/09-env-exposure.md`
