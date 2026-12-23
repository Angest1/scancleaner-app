---
name: containerize-shared-host
description: Adapt a project to run in containers on a host shared by several projects behind one edge reverse proxy - collision-free dev setup, production compose with no published ports, namespaced resources, persistent volumes, env contract and proxy awareness. Read when dockerizing a project, writing a production compose file, deploying to a shared server, adding a domain, or fixing port, container name, network or volume collisions between projects.
---

# Containerize for a Shared Host Skill

## Purpose & Scope

Make a project coexist with others on one server that exposes a single edge reverse proxy (TLS, routing by hostname). The skill defines the contract every project must meet (names, ports, networks, volumes, secrets, runtime behavior) and the procedure to adapt a new or existing project without breaking its development workflow.

The contract is stated in terms of roles (edge proxy, shared proxy network, project namespace, public hostname, persistent volume). Docker Compose with Traefik is the reference implementation in `contract.md` and `templates.md`; the same roles map to other orchestrators and proxies. Hardening rules (non-root, resource limits, socket proxy, origin lockdown behind a CDN) live in `.agents/skills/container-vps-hardening/SKILL.md`; this skill does not repeat them.

## When to Use

- Dockerizing a project, or creating a production or staging compose file for a shared server.
- Adding a domain or subdomain to a project on the server.
- Two projects collide on host ports, container names, networks, volumes or router names.
- Preparing a project to sit behind the edge proxy (forwarded headers, HTTPS URLs, secure cookies).

## Preconditions & Inputs

- A project with a way to build and run (manifest, existing Dockerfile or run instructions).
- The host conventions: the project's server guide if one exists, otherwise the defaults in `contract.md` (confirm the proxy network name and certificate resolver name).
- Public hostname(s) for production and, if used, staging.
- Whether a CDN or WAF proxies the hostname (decides whether `container-vps-hardening` origin lockdown applies).

## Discovery Phase

1. **Host conventions**: look for the server guide and any specification in the repository or its docs (`docs/`, `README`, deployment notes). Extract the proxy network name, certificate resolver, applications directory layout, naming rules and the dev port registry location. Ask the person only for facts that cannot be found: hostname, slug, proxy network name if different from the default.
2. **Stack and runtime shape**: read manifests and existing Docker files. Decide the shape: (A) an application process plus a separate web server (for example an FPM or WSGI app behind a static-serving web server), or (B) a single container that serves HTTP itself.
3. **Services and state**: list required services (database, cache, queue worker, scheduler, realtime), every path written at runtime (uploads, caches, generated assets) and whether a frontend build step exists.
4. **Collision scan**: inspect existing compose files for explicit container names, host ports, global network or volume names, missing project names and `latest` tags. Run `bash .agents/audit/scan.sh compose` when installed.
5. **Existing development data**: list named volumes and the project name Compose used before (usually the directory name) so renaming does not orphan data.
6. **Sibling projects** (if the host's application directory is accessible): collect used slugs, hostnames and dev ports to avoid duplicates.

## Workflow & Method

```mermaid
flowchart TD
    A["Discover conventions, shape, state, collisions"] --> B["Adjust dev compose: name, ports, loopback"]
    B --> C["Production image: multi-stage, entrypoint"]
    C --> D["Production compose: no ports, proxy network, labels"]
    D --> E["Env contract and secrets"]
    E --> F["App behind the proxy: forwarded headers, https URL"]
    F --> G["Validate: config, build, acceptance checklist"]
    G --> H["Document in project README and port registry"]
```

1. **Adjust development compose.** Keep the person's workflow (bind mounts, hot reload). Apply only what avoids collisions: explicit top-level `name` (reuse the previous project name if volumes already hold data), remove every `container_name`, port numbers from variables with defaults from the registry, and databases, caches and admin panels bound to loopback only.
2. **Build the production image** (`docker/prod/Dockerfile`, multi-stage, build context at the repository root): code and dependencies inside the image, no development dependencies, frontend assets compiled in a build stage and copied, runtime stage as small as practical. Add an entrypoint that prepares directories, fails when a required secret is missing, waits for the database, migrates only in the main container, warms caches and then execs the process. Update `.dockerignore` to exclude `.git`, `.env*` (except the example), dependency directories and runtime data.
3. **Write the production compose** from the matching template: explicit project name, no `ports`, only the web-facing service on the proxy network, routing labels using the unique `APP_SLUG` and `APP_DOMAIN`, named volumes for everything persistent, restart policies, database health check with `service_healthy` dependencies, separate scheduler and worker services using the same image with migrations disabled.
4. **Define the env contract.** Commit `.env.production.example` with the compose-level variables (`APP_SLUG`, `APP_DOMAIN`, `APP_ENV_FILE`, `PROXY_NETWORK`, database root secret, timezone) and the application variables. Ignore the real env files in git. The same file feeds interpolation and container environment.
5. **Make the app proxy-aware.** Trust forwarded headers from the proxy network (framework-specific setting), set the public URL to `https://`, secure cookies in production, bind to all interfaces inside the container.
6. **Validate** (next section), then **document**: a short README section with production and staging commands, the hostname, the volumes that hold data, and the port registry entry.
7. **If a CDN or WAF fronts the hostname**, apply origin lockdown (`container-vps-hardening`, `OPS-01.13` to `OPS-01.18`): one opt-in label on the web router. Do not edit the shared proxy configuration yourself unless asked; hand the person the exact change.

## Outputs & Artifacts

- Adjusted `docker-compose.yml` (development) and new `docker-compose.prod.yml`.
- `docker/prod/Dockerfile`, entrypoint, web server config (shape A) and runtime config files.
- `.env.production.example`, `.dockerignore`, `.gitattributes` (LF for shell scripts), `.gitignore` entries.
- README section and a port registry entry.
- A short report listing deviations from the contract and any shared-proxy change the person must make.

## Safe Actions & Guardrails

- Production never publishes host ports and never attaches the database or application to the proxy network; only the web-facing service joins it.
- No `container_name`, no global network or volume names, no `image:` on services that have `build`.
- Never copy `.env` files into images; never commit secrets; never print them in reports.
- Never run `down -v` (or any volume deletion) in instructions for production without an explicit warning.
- Do not break the existing development workflow: ports in use, volumes with data, hot reload.
- Do not change the shared proxy, other projects or the host; report required changes instead.
- Before starting containers, list what already runs (`docker ps`) and leave other projects' containers, networks and volumes untouched. When the usual host port is taken, use an alternate port from configuration (`APP_PORT`, the public base URL) instead of stopping the other service.
- Do not start or deploy to a production host from this skill; validate locally and hand over commands.

## Validation & Verification

```bash
docker compose config --quiet
APP_ENV_FILE=.env.production.example \
  docker compose -f docker-compose.prod.yml --env-file .env.production.example config --quiet
docker compose -f docker-compose.prod.yml --env-file .env.production.example build   # when a daemon is available
bash .agents/audit/scan.sh compose
```

- Walk the acceptance checklist in `contract.md` and record each item.
- Check two stacks can run side by side: distinct project names, no shared host ports, distinct router names.
- In a staging or local environment with the proxy: the hostname answers over HTTPS, the app sees the right scheme and client address, and data survives `down` then `up`.
- If a CDN fronts the host, run the origin probe from `container-vps-hardening`.

## Failure Handling & Rollback

- Dev data seems lost after adding a project name: Compose now uses a different volume prefix. Set `name` back to the previous value (find it from `docker volume ls`); never delete volumes to "fix" it.
- 502 from the proxy: the upstream alias or internal port does not match; check the web server config alias and the router's service port.
- 404 from the proxy: router rule, hostname, slug, network label or `traefik.enable` is wrong; labels apply only after the container is recreated.
- Certificate not issued: DNS does not point to the host, ports are blocked, or the CDN mode interferes with the challenge.
- Failed deploy or rebuild: go back to the image tagged before the change (`container-vps-hardening` OPS-01.19). If the new version applied migrations, restore that image together with the data copy taken before it: the old image does not start on the new schema. Keep migrations backward compatible (`regression-analysis`).

## Success Criteria

- Every item of the acceptance checklist passes.
- The project and a sibling project can run on the same host with no collisions.
- Production traffic reaches the app only through the edge proxy; no host ports published.
- Data lives in named volumes and survives container recreation.
- Secrets are only in untracked env files; the image contains none.

## Anti-Patterns & Traps

- Generic network aliases (`app`, `db`) on the shared proxy network resolving to another project's container.
- Running migrations from every replica or worker at once.
- Bind-mounting source code in production.
- Joining the database to the proxy network "for convenience".
- Renaming the project in dev and orphaning its volumes.
- Hard-coding the hostname or slug instead of variables.
- Duplicated slugs: two projects fighting for one router name.

## Lightweight Variant

For a single-container HTTP project (shape B): add an explicit project name, drop `container_name`, build a multi-stage image, write the short production compose from `templates.md` (one service on the internal and proxy networks, labels, env file), commit `.env.production.example`, validate with `docker compose config`, and add the README lines.
