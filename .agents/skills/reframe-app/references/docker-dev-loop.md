# Docker Dev-Loop & Low-Noise Terminal Flags

Avoid full image rebuilds and token-burning terminal dumps during day-to-day local development and autonomous runs.

## 1. Fast Dev-Loop with `compose.override.yml` (`develop.watch`)

Keep the base `compose.yml` production-clean and layer a local `compose.override.yml` using Docker Compose Watch so source edits hot-reload while only manifest/lockfile changes trigger a rebuild:

```yaml
services:
  web:
    develop:
      watch:
        - action: sync
          path: ./src
          target: /app/src
        - action: rebuild
          path: ./package.json
        - action: rebuild
          path: ./pnpm-lock.yaml
  api:
    develop:
      watch:
        - action: sync
          path: ./app
          target: /app/app
        - action: rebuild
          path: ./pyproject.toml
```

Run `docker compose up --watch` (works for Next.js, Vite, FastAPI/uvicorn `--reload`, etc.). Never rebuild the whole image after a 3-line source edit.

## 2. Layer Ordering & BuildKit Cache Mounts

Copy lockfiles and install dependencies **before** copying application source, and mount package caches with BuildKit (`# syntax=docker/dockerfile:1.7`):

```dockerfile
# Node / pnpm
COPY package.json pnpm-lock.yaml ./
RUN --mount=type=cache,id=pnpm,target=/pnpm/store pnpm install --frozen-lockfile

# Python / uv or pip
COPY pyproject.toml uv.lock ./
RUN --mount=type=cache,target=/root/.cache/uv uv sync --frozen --no-dev

# Rust / cargo
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release
```

## 3. Host/WSL2 Fast Tests Against Containerized Infra

Run only stateful dependencies (`postgres`, `redis`, `minio`) in Docker (`docker compose up -d postgres redis`) and execute unit/integration tests directly on the host/WSL2 against `localhost` ports. Keep container image builds for release verification or Dockerfile changes.

## 4. Low-Noise Native CLI Flags & `pingelo-exec.mjs`

Always wrap noisy build/test commands through `pingelo-exec.mjs` (`.agents/scripts/pingelo-exec.mjs` in installed repos, `scripts/pingelo-exec.mjs` in the Hub) so ANSI/progress bars are stripped, secrets are redacted, and `.raw.log` is preserved on disk while only the exact error block enters context:

- Docker logs: `docker compose logs --tail=60 --since=2m --no-log-prefix <service>`
- Docker build: `docker compose build --progress=plain` (paired with `pingelo-exec.mjs`)
- JS/TS tests: `vitest run --reporter=dot`
- Python tests: `pytest -q --tb=short`
- Rust tests: `cargo test -q`
- GitHub Actions: `gh run view <id> --log-failed`
