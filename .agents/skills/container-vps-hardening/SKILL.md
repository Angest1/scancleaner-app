---
name: container-vps-hardening
description: Harden Docker, Traefik and a shared VPS - non-root containers, isolated networks per project, no published databases, Docker socket proxy, dashboard protection, TLS middlewares, origin lockdown behind a CDN or WAF, host firewall and SSH, secrets handling, volume persistence tests. Read before changing compose files, proxy configuration, CDN settings or the server.
metadata:
  kind: guardrail
  pack: ops
---

# Container and VPS Hardening Guardrail

## Purpose & Scope

A shared VPS runs several projects behind one Traefik. A single weakness (exposed database port, mounted Docker socket, shared network) can expose all of them. This skill sets the container, proxy and host baseline.

## Applies When

Dockerfiles, compose files, Traefik static or dynamic configuration, firewall or SSH changes, new service on the VPS, deployment pipelines.

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-01.1 | Containers run as non-root with `cap_drop: [ALL]`, `no-new-privileges`, read-only root filesystem where possible, and CPU, memory and PID limits | H |
| OPS-01.2 | Images use pinned tags or digests, minimal bases and multi-stage builds; no source control data, tests or build tools in the final image | M |
| OPS-01.3 | Databases, caches and object stores use `expose` or internal networks, never published `ports`; only the proxy publishes 80 and 443 | C |
| OPS-01.4 | Each project has its own Docker network; shared networks carry only the proxy-facing services | H |
| OPS-01.5 | Traefik: `api.insecure=false`, dashboard behind auth plus IP allowlist or disabled, `exposedByDefault=false`, ACME storage with 600 permissions | H |
| OPS-01.6 | The Docker socket is not mounted into application containers; Traefik reaches it through a read-only socket proxy | C |
| OPS-01.7 | Router middlewares apply security headers, rate limit, in-flight limit and request-size buffering (see `web-hardening`, `rate-limiting`) | H |
| OPS-01.8 | Secrets come from an out-of-repo env file with restrictive permissions or Docker secrets; none in compose files committed to git | H |
| OPS-01.9 | Host: SSH key-only without root login, firewall allowing only 22, 80 and 443, intrusion banning (fail2ban or CrowdSec), automatic security updates, time sync | H |
| OPS-01.10 | Volumes are named, mounted at the data directory the image actually uses, and a recreate test proves data persists (`down` then `up`) | H |
| OPS-01.11 | Production compose has no dev bind mounts, debug ports or `latest` tags; health checks and restart policies are defined | M |
| OPS-01.12 | Staging and production are separate, and production data never flows to development | M |
| OPS-01.13 | When a CDN or WAF proxies a site, the origin refuses direct HTTP and HTTPS from non-CDN addresses for that site's routes, using a per-router allowlist of the provider's published ranges | H |
| OPS-01.14 | The range list is generated from the provider's official endpoints, validated, written atomically, hot-reloaded and refreshed on a schedule; a failed refresh keeps the last good list and alerts | M |
| OPS-01.15 | The allowlist is opt-in per router, never entrypoint-wide, so non-proxied hostnames, certificate issuance and other projects on the host are unaffected | M |
| OPS-01.16 | The allowlist is not treated as sufficient against other customers of the same CDN: a secret origin header, authenticated origin pulls with an own certificate, or a tunnel closes that path for high-value sites | M |
| OPS-01.17 | With the origin locked, client addresses come only from trusted CDN headers; applications never trust a CDN client-address header while direct access is possible | H |
| OPS-01.18 | A tested direct-origin probe returns 403 or 404, the CDN path returns 200, and a break-glass procedure to disable the lock is written in the runbook | M |
| OPS-01.19 | A running service with data is never rebuilt or replaced without a way back: the current image keeps a tag (`previous-<change>`), the build happens while the old container still serves, the data is copied with the service stopped and the copy is opened and checked (integrity, row counts) before the new container starts, and afterwards health, logs, applied migrations and the same counts are compared. When the new version applies migrations, the rollback restores image and data together, and the report says which case it is | H |
| OPS-01.20 | A project that runs in Docker has a development mode with live reload in a separate compose override: styles, scripts and images show on save, compiled code rebuilds by itself while the last good version keeps serving. The production image contains none of it | M |
| OPS-01.21 | The development site opens from a phone through a tunnel: only in development mode, a closed list of tunnel domains is treated as the local address, so canonical redirects and origin checks do not send the phone to `127.0.0.1`. Foreign hosts and origins are still rejected, and a test proves both | M |

## Detection

- `docker ps --format` for published ports; `ss -tlnp` on the host from outside via `nmap` against the public IP.
- `docker inspect` for user, capabilities, mounts; `rg -n "docker.sock" .`.
- Review Traefik static and dynamic config and compose files.
- `bash .agents/audit/scan.sh compose` flags `container_name`, published ports in production compose, unbound dev ports, mounted Docker socket and missing `.dockerignore` entries.
- Behind a CDN or WAF: from a machine outside it run `bash .agents/audit/scan.sh origin https://app.example.com <origin-ip>`; a 2xx answer means the edge can be bypassed.

## Fix Recipes

```yaml
services:
  app:
    user: "10001:10001"
    read_only: true
    tmpfs: ["/tmp"]
    cap_drop: ["ALL"]
    security_opt: ["no-new-privileges:true"]
    deploy: { resources: { limits: { cpus: "1.0", memory: 512M } } }
    networks: [proj_internal, traefik_public]
  db:
    networks: [proj_internal]   # no ports published
networks:
  proj_internal: { internal: true }
  traefik_public: { external: true }
```

- Socket proxy: run a socket-proxy container that exposes only the read endpoints Traefik needs and point Traefik's Docker provider at it.
- Volume test: `docker compose down && docker compose up -d` then verify the data still exists.
- Origin lockdown: follow `origin-lockdown.md` in this skill's folder. Generate the shared middleware file with `scripts/cdn-allowlist.sh --out <dynamic-dir>/cdn-allowlist.yml` (scheduled daily), then opt in one router per project with the label `traefik.http.routers.${APP_SLUG}.middlewares=cf-only@file`. Add the secret-header or mutual-TLS tier when the site is a real attack target.

## Verification

- External port scan shows only 80 and 443.
- Traefik dashboard returns 401 or 403 from the internet.
- `docker inspect` shows non-root, dropped capabilities and limits.
- Recreate test passes for every stateful service.
- Direct-origin probe returns 403 or 404 while the public hostname through the CDN returns 200; certificate renewal still succeeds.

## Anti-Patterns & Traps

- Publishing `5432:5432` "temporarily".
- One flat network shared by every project.
- Mounting `/var/run/docker.sock` into a web app.
- Volume mounted at the wrong path so data lives in the container layer and disappears on recreate.
- Allowlisting the CDN's ranges at the entrypoint for every router, or relying on a host firewall rule that container-published ports bypass.
- Hand-copied CDN ranges that are never refreshed.
- Treating the IP allowlist as proof against a determined attacker: other customers of the same CDN share its ranges.

## Remediation Prompt

`prompts/remediation/23-container-traefik-vps.md` and, for origin lockdown behind a CDN or WAF, `prompts/remediation/26-origin-lockdown.md`. Related procedure skill: `.agents/skills/containerize-shared-host/SKILL.md`.
