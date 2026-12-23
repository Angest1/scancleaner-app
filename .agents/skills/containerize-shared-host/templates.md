# Shared Host Templates

Skeletons for the contract in `contract.md`. Replace `myapp`, ports, images and commands with the project's real values discovered in the Discovery Phase. Stack-specific lines are marked `STACK:`.

## A. Production compose, shape A (application process plus web server)

Worked example: PHP-FPM application with a separate web container, queue-less. Adapt services to the project.

```yaml
name: myapp-prod

x-app: &app
  build:
    context: .
    dockerfile: docker/prod/Dockerfile
    target: app
  restart: unless-stopped
  env_file: ${APP_ENV_FILE:-.env.production}
  volumes:
    - storage:/var/www/html/storage
    - uploads:/var/www/html/public/uploads
  depends_on:
    db:
      condition: service_healthy

services:
  app:
    <<: *app
    environment: { DB_HOST: db, DB_PORT: 3306 }
    networks:
      internal:
        aliases: [myapp-app]        # unique alias: the web server upstream uses this name

  scheduler:
    <<: *app
    command: ["php", "artisan", "schedule:work"]      # STACK: the project's scheduler command
    environment: { DB_HOST: db, DB_PORT: 3306, RUN_MIGRATIONS: "false" }
    networks: [internal]

  # worker: same as scheduler with the queue command, e.g. ["php","artisan","queue:work","--tries=3"]

  web:
    build:
      context: .
      dockerfile: docker/prod/Dockerfile
      target: web
    restart: unless-stopped
    depends_on: [app]
    volumes:
      - uploads:/var/www/html/public/uploads:ro
    networks: [internal, proxy]     # the only service on the proxy network
    labels:
      - "traefik.enable=true"
      - "traefik.docker.network=${PROXY_NETWORK:-proxy}"
      - "traefik.http.routers.${APP_SLUG:?}.rule=Host(`${APP_DOMAIN:?}`)"
      - "traefik.http.routers.${APP_SLUG}.entrypoints=websecure"
      - "traefik.http.routers.${APP_SLUG}.tls.certresolver=letsencrypt"
      - "traefik.http.services.${APP_SLUG}.loadbalancer.server.port=80"
      # Behind a CDN or WAF, add: - "traefik.http.routers.${APP_SLUG}.middlewares=cf-only@file"

  db:
    image: mysql:8.0                # STACK: the project's database; pin the tag
    restart: unless-stopped
    environment:
      MYSQL_DATABASE: ${DB_DATABASE:?}
      MYSQL_USER: ${DB_USERNAME:?}
      MYSQL_PASSWORD: ${DB_PASSWORD:?}
      MYSQL_ROOT_PASSWORD: ${DB_ROOT_PASSWORD:?}
    volumes: [db:/var/lib/mysql]    # must be the image's real data directory
    networks: [internal]
    healthcheck:
      test: ["CMD", "mysqladmin", "ping", "-h", "localhost", "--silent"]
      interval: 10s
      timeout: 5s
      retries: 12

networks:
  internal:
  proxy:
    external: true
    name: ${PROXY_NETWORK:-proxy}

volumes:
  storage:
  uploads:
  db:
```

The web server's upstream uses the alias, never a generic name: in the web config, `fastcgi_pass myapp-app:9000;` (see section G).

## B. Production compose, shape B (single HTTP container)

```yaml
name: myapi-prod

services:
  api:
    build: { context: ., dockerfile: docker/prod/Dockerfile }
    restart: unless-stopped
    env_file: ${APP_ENV_FILE:-.env.production}
    networks: [internal, proxy]
    labels:
      - "traefik.enable=true"
      - "traefik.docker.network=${PROXY_NETWORK:-proxy}"
      - "traefik.http.routers.${APP_SLUG:?}.rule=Host(`${APP_DOMAIN:?}`)"
      - "traefik.http.routers.${APP_SLUG}.entrypoints=websecure"
      - "traefik.http.routers.${APP_SLUG}.tls.certresolver=letsencrypt"
      - "traefik.http.services.${APP_SLUG}.loadbalancer.server.port=3000"   # the port the app listens on

networks:
  internal:
  proxy:
    external: true
    name: ${PROXY_NETWORK:-proxy}
```

The process must listen on `0.0.0.0`. Add database or cache services on the `internal` network only, with named volumes and health checks as in template A.

## C. Development compose pattern (no collisions)

```yaml
name: myapp                          # reuse the previous project name if volumes already hold data

services:
  app:
    build: .
    volumes: [".:/var/www/html"]     # bind mount and hot reload are fine in development
    ports: ["${APP_PORT:-8090}:80"]
  db:
    image: mysql:8.0
    ports: ["127.0.0.1:${DB_PORT:-3307}:3306"]    # loopback only
    volumes: [db:/var/lib/mysql]
  # admin panel, mail catcher, cache: same rule, bind to 127.0.0.1
volumes:
  db:
```

No `container_name`. Ports come from variables with defaults taken from the host's registry.

## D. `.env.production.example`

```dotenv
# Compose-level variables (also used for interpolation with --env-file)
APP_SLUG=myapp                 # unique on the whole server
APP_DOMAIN=app.example.com
APP_ENV_FILE=.env.production
PROXY_NETWORK=proxy
TZ=UTC
DB_ROOT_PASSWORD=change-me     # placeholders only in this committed file

# Application variables
APP_ENV=production
APP_URL=https://app.example.com
APP_KEY=                       # STACK: required application secret; the entrypoint fails when empty
DB_DATABASE=myapp
DB_USERNAME=myapp
DB_PASSWORD=change-me
```

Real files (`.env.production`, `.env.staging`) are git-ignored and live only on the host with restrictive permissions.

## E. Production Dockerfile skeleton (multi-stage)

```dockerfile
# Stage 1: base runtime plus system packages              STACK: base image and extensions
FROM <runtime-image> AS base
WORKDIR /app

# Stage 2: frontend build (only when the project compiles assets)
FROM <node-image> AS assets
WORKDIR /app
COPY package.json <lockfile> ./
RUN <frozen install of all dependencies>
COPY . .
RUN <build command>

# Stage 3: application image
FROM base AS app
COPY <dependency manifests> ./
RUN <install production dependencies only>
COPY . .
COPY --from=assets /app/<build-output> ./<build-output>
COPY docker/prod/entrypoint.sh /usr/local/bin/app-entrypoint
RUN chmod +x /usr/local/bin/app-entrypoint
ENTRYPOINT ["app-entrypoint"]
CMD ["<main process>"]

# Stage 4 (shape A only): web server with the public files
FROM <web-server-image> AS web
COPY docker/prod/<web-config> /etc/<web-server>/conf.d/default.conf
COPY --from=app /app/<public-dir> /var/www/html/<public-dir>
```

Per-stack production install line:

| Stack | Install without development dependencies | Runtime stage idea |
|---|---|---|
| PHP | `composer install --no-dev --prefer-dist --optimize-autoloader` | FPM image plus web stage |
| Node | `npm ci --omit=dev` or `pnpm install --prod --frozen-lockfile` | slim Node image, run as non-root user |
| Python | `pip install --no-cache-dir -r requirements.txt` or `uv sync --frozen --no-dev` | slim image, WSGI or ASGI server |
| Go | `CGO_ENABLED=0 go build -o app ./cmd/...` | minimal or distroless image |
| JVM | `./gradlew bootJar` or `mvn -DskipTests package` | JRE image |
| .NET | `dotnet publish -c Release -o out` | ASP.NET runtime image |
| Static site | build command in the assets stage | web server image only |

## F. Entrypoint skeleton (`docker/prod/entrypoint.sh`)

```sh
#!/bin/sh
set -e

# 1. Required secret: fail fast
: "${APP_KEY:?APP_KEY is required}"                       # STACK: the project's required secret

# 2. Writable directories and permissions
mkdir -p storage/logs storage/framework                    # STACK: runtime paths
chown -R www-data:www-data storage 2>/dev/null || true    # STACK: runtime user

# 3. Wait for the database (bounded)
i=0
until nc -z "${DB_HOST:-db}" "${DB_PORT:-3306}"; do        # the image must include nc or use the stack's client
  i=$((i + 1)); [ "$i" -gt 60 ] && { echo "database not reachable"; exit 1; }
  sleep 2
done

# 4. Migrations only in the main container
if [ "${RUN_MIGRATIONS:-true}" = "true" ]; then
  php artisan migrate --force                              # STACK: the project's migration command
fi

# 5. Warm caches
php artisan config:cache                                   # STACK: optional

# 6. Hand over to the main process
exec "$@"
```

Keep scripts LF-terminated (`.gitattributes`: `*.sh text eol=lf`).

## G. Web server config for shape A (Nginx to FPM example)

```nginx
server {
    listen 80;
    root /var/www/html/public;
    index index.php;

    location / { try_files $uri /index.php?$query_string; }

    location ~ \.php$ {
        fastcgi_pass myapp-app:9000;          # unique alias from the compose file
        include fastcgi_params;
        fastcgi_param SCRIPT_FILENAME /var/www/html/public$fastcgi_script_name;
    }

    location ~ /\.(?!well-known) { deny all; }
    client_max_body_size 10m;                 # keep consistent with the app's upload limit
}
```

For other stacks the web server proxies to the application port (`proxy_pass http://myapp-app:<port>;`) and serves static assets directly.

## H. Ignore files

`.dockerignore`:

```gitignore
.git
.env*
!.env.example
!.env.production.example
node_modules
vendor
*.log
storage/logs
storage/framework
public/uploads
public/build
```

`.gitignore` additions: `.env.production`, `.env.staging`. `.gitattributes`: `*.sh text eol=lf`.
