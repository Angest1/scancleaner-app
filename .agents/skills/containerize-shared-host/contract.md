# Shared Host Contract

The rules every project must satisfy to share one server with others. Roles first, reference implementation second (Docker Compose and Traefik). Replace names with the host's real conventions from its server guide.

## 1. Roles

| Role | Meaning | Reference implementation |
|---|---|---|
| Edge proxy | The only process that publishes ports 80 and 443; terminates TLS, redirects HTTP to HTTPS, routes by hostname | Traefik with an ACME resolver |
| Proxy network | Shared network joined only by web-facing services of each project | external Docker network named `proxy` |
| Project directory | One checkout per project and environment on the host | `<apps-dir>/<project>[-staging]` |
| Project namespace | Prefix applied to every container, network and volume of a project | Compose project name |
| Slug | Server-unique identifier used for router and service names | `APP_SLUG` |
| Public hostname | One or more hostnames routed to the project | `APP_DOMAIN` |

## 2. Naming

| Element | Rule |
|---|---|
| Project name | Explicit `name:` in every compose file. Production `<project>-prod`; staging passes `-p <project>-staging`; development `<project>` |
| Containers | No `container_name`; the engine generates `<project>-<service>-N` |
| Internal networks | Declared without `name:` so the engine prefixes them |
| Volumes | Named, without a global `name:` so the engine prefixes them |
| Images | No `image:` on services with `build` |
| Router and service names (proxy) | `${APP_SLUG}`, unique across the whole server |

## 3. Ports

- Production: no `ports:` at all. Access enters only through the edge proxy.
- Development: host ports come from variables with defaults from the port registry (section 10). Databases, caches, admin panels and mail catchers bind to `127.0.0.1` only, because published container ports commonly bypass host firewall rules.

## 4. Networks

- Only the web-facing service joins the proxy network. Application, database, cache and workers stay on the project's internal network.
- If the web service resolves upstreams by name (for example an FPM upstream), give the application service a unique alias on the internal network (`<project>-app`). On the shared proxy network, generic names can resolve to another project's container.

## 5. Routing labels (web-facing service)

```yaml
labels:
  - "traefik.enable=true"
  - "traefik.docker.network=${PROXY_NETWORK:-proxy}"
  - "traefik.http.routers.${APP_SLUG:?}.rule=Host(`${APP_DOMAIN:?}`)"
  - "traefik.http.routers.${APP_SLUG}.entrypoints=websecure"
  - "traefik.http.routers.${APP_SLUG}.tls.certresolver=letsencrypt"
  - "traefik.http.services.${APP_SLUG}.loadbalancer.server.port=80"   # container's internal port
```

Several hostnames: ``Host(`a.example`) || Host(`www.a.example`)``. Behind a CDN or WAF add the origin lockdown label from `container-vps-hardening` (`middlewares=cf-only@file`). Other proxies: the same four facts (hostname, TLS, internal port, shared network) expressed in their own configuration.

## 6. Production image

- Multi-stage, build context at the repository root, `docker/prod/Dockerfile`.
- Code and dependencies inside the image; no bind mount of source.
- Dependencies without development extras.
- Frontend assets compiled in a build stage and copied to the final image.
- `.dockerignore` excludes `.git`, `.env*` (except the example), dependency directories, logs, caches, uploads and generated assets.
- Shell scripts have LF line endings (`.gitattributes`: `*.sh text eol=lf`).

## 7. Runtime

- Entrypoint: prepare directories and permissions, fail if a required secret is missing, wait for the database, run migrations only in the main container (`RUN_MIGRATIONS=false` for workers and schedulers), warm caches, then run the process without root where possible.
- Persistent data only in named volumes (database, storage, uploads).
- Files generated at runtime that the web server must serve live in a volume shared between application and web service (mounted read-only in the web service).
- `restart: unless-stopped` everywhere; a health check on the database and `depends_on` with `condition: service_healthy`.
- Logs to stdout and stderr in addition to files.
- Scheduled work runs in a dedicated scheduler service, not in the host's cron.

## 8. Variables and secrets

- `.env.production.example` is committed; `.env.production` and `.env.staging` are git-ignored.
- One file serves interpolation (`--env-file`) and container environment (`env_file: ${APP_ENV_FILE:-.env.production}`).
- Required variables fail fast: `${VAR:?message}`.
- Minimum compose-level variables: `APP_SLUG`, `APP_DOMAIN`, `APP_ENV_FILE`, `PROXY_NETWORK`, database root secret, `TZ`.

## 9. Application behind the proxy

- Trust forwarded headers from the proxy network only (framework setting; for example Laravel `trustProxies`, Express `trust proxy`, Django `SECURE_PROXY_SSL_HEADER`). Prefer the proxy network range over a wildcard when it is known.
- Public URL uses `https://`; cookies are secure in production.
- The process listens on `0.0.0.0` inside the container, not `localhost`.

## 10. Development port registry (template)

Keep one registry per host in the server guide so development stacks do not collide. Suggested allocation: one block of 10 ports per project, starting at a reserved base.

| Project | App | Admin panel | Database (127.0.0.1) | Other |
|---|---|---|---|---|
| `<project-a>` | 8090 | 8091 | 3307 | |
| `<project-b>` | 8100 | 8101 | 3308 | cache 6308 (127.0.0.1) |

New projects take the next free block. Update the registry in the same change that adds the project.

## 11. Acceptance checklist

- [ ] `docker compose config --quiet` passes for development, and the production file passes with `APP_ENV_FILE=.env.production.example` and `--env-file .env.production.example`.
- [ ] No `container_name` in any compose file.
- [ ] Explicit `name:` in both compose files; development keeps its existing volumes.
- [ ] Production has no `ports:`; development databases and panels bind to `127.0.0.1`.
- [ ] Only the web-facing service is on the proxy network, with all routing labels and a unique `APP_SLUG`.
- [ ] Internal upstreams use a unique project alias.
- [ ] Everything persistent is in named volumes.
- [ ] Migrations run only in the main container.
- [ ] `.env.production.example` is committed; real env files are ignored; `.dockerignore` excludes `.env*`.
- [ ] The app trusts the proxy and uses `https://` as its public URL.
- [ ] The project README documents production and staging commands.
- [ ] If a CDN or WAF fronts the hostname: origin lockdown applied and the direct-origin probe passes.

## 12. Optional: origin lockdown behind a CDN

Keeps visitors from bypassing the CDN or WAF by connecting to the origin address. One shared middleware file is generated from the CDN's published ranges (shared proxy, once per host); each project opts in with one router label. Full procedure, tiers, rollout and verification: `.agents/skills/container-vps-hardening/origin-lockdown.md`.
