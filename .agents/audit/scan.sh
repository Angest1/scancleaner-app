#!/usr/bin/env bash
# Heuristic static scanner for the guardrail skills. Dependency-free (bash + grep + find + git optional).
# It surfaces candidates; a human or agent must triage every finding. Absence of findings is not proof of compliance.
# Usage:
#   bash scan.sh <check> [path|url] [--history] [--strict]
#   checks: third-party replay trackers secrets envleak sourcemaps ratelimit unsubscribe agegate dmca compose analytics adsense seo tests traceability meta ai headers debugroutes origin all
#   meta: Meta platform and WhatsApp integration smells; ai: LLM provider and chatbot smells
#   tests: fake-test smells and test-configuration integrity; traceability [project] [requirements-path]: requirement IDs vs tests
#   seo/adsense accept a URL for live checks: scan.sh seo https://example.com
#   origin:  scan.sh origin https://app.example.com <origin-ip>   (run from outside the CDN: proves direct-IP access is refused)
# Exit code: 0 normally; 1 with --strict when any HIGH finding exists.
set -u

CHECK="${1:-all}"; shift || true
TARGET="."; EXTRA=""; STRICT=0; HISTORY=0; POS=0
for arg in "$@"; do
  case "$arg" in
    --strict) STRICT=1 ;;
    --history) HISTORY=1 ;;
    *) POS=$((POS + 1)); if [ "$POS" -eq 1 ]; then TARGET="$arg"; else EXTRA="$arg"; fi ;;
  esac
done

HIGH=0; TOTAL=0
EXCL_DIRS=(--exclude-dir=node_modules --exclude-dir=vendor --exclude-dir=.git --exclude-dir=.gradle --exclude-dir=storage --exclude-dir=.agents --exclude-dir=.claude --exclude-dir=coverage --exclude-dir=__pycache__)
EXCL_FILES=(--exclude=*.lock --exclude=package-lock.json --exclude=pnpm-lock.yaml --exclude=yarn.lock --exclude=composer.lock --exclude=*.min.js --exclude=*.min.css --exclude=*.png --exclude=*.jpg --exclude=*.jpeg --exclude=*.gif --exclude=*.webp --exclude=*.ico --exclude=*.woff --exclude=*.woff2 --exclude=*.ttf --exclude=*.map --exclude=*.apk --exclude=*.jar --exclude=*.zip)
EXCL_BUILD=(--exclude-dir=.next --exclude-dir=dist --exclude-dir=build --exclude-dir=out --exclude-dir=.nuxt --exclude-dir=.svelte-kit)

report() { # severity check file:line text
  TOTAL=$((TOTAL + 1))
  [ "$1" = "HIGH" ] && HIGH=$((HIGH + 1))
  printf '[%s] %-12s %s\n' "$1" "$2" "$3"
}

# grep wrapper: scan_pattern SEVERITY CHECK REGEX [extra grep args...]
scan_pattern() {
  local sev="$1" chk="$2" re="$3"; shift 3
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_FILES[@]}" "$@" -e "$re" "$TARGET" 2>/dev/null | cut -c1-220 | while IFS= read -r line; do
    printf '[%s] %-12s %s\n' "$sev" "$chk" "$line"
  done
}

count_lines() { grep -c . ; }

check_third_party() {
  echo "== third-party: hosts that leak visitor IPs (source, excluding build dirs)"
  local re='fonts\.googleapis\.com|fonts\.gstatic\.com|use\.typekit\.net|kit\.fontawesome\.com|cdnjs\.cloudflare\.com|cdn\.jsdelivr\.net|unpkg\.com|cdn\.tailwindcss\.com|ajax\.googleapis\.com|maxcdn\.bootstrapcdn\.com|stackpath\.bootstrapcdn\.com|google\.com/recaptcha|gstatic\.com/recaptcha|youtube\.com/embed|gravatar\.com|platform\.twitter\.com|connect\.facebook\.net|maps\.googleapis\.com|maps\.gstatic\.com'
  out=$(scan_pattern HIGH third-party "$re" "${EXCL_BUILD[@]}")
  [ -n "$out" ] && { echo "$out"; HIGH=$((HIGH + $(echo "$out" | count_lines))); TOTAL=$((TOTAL + $(echo "$out" | count_lines))); }
  echo "== third-party: built output (if present)"
  for d in .next/static .next/server dist build out public; do
    [ -d "$TARGET/$d" ] && { out=$(grep -rIlE "$re" "$TARGET/$d" 2>/dev/null | head -20); [ -n "$out" ] && { echo "$out" | while IFS= read -r f; do printf '[HIGH] %-12s build output references external host: %s\n' third-party "$f"; done; HIGH=$((HIGH + $(echo "$out" | count_lines))); TOTAL=$((TOTAL + $(echo "$out" | count_lines))); }; }
  done
  echo "== third-party: info (build-time font loaders are acceptable)"
  scan_pattern INFO third-party 'next/font/google' "${EXCL_BUILD[@]}" | head -5
}

check_replay() {
  echo "== replay: session replay, heatmaps, keystroke capture"
  local re='hotjar|fullstory|clarity\.ms|microsoft.*clarity|logrocket|smartlook|mouseflow|luckyorange|inspectlet|rrweb|replayIntegration|replaysSessionSampleRate|replaysOnErrorSampleRate|session_recording|sessionRecording|disable_session_recording|session_replay|sessionReplay|uxcam|heapanalytics|FS\.identify|datadogRum'
  out=$(scan_pattern HIGH replay "$re" "${EXCL_BUILD[@]}")
  [ -n "$out" ] && { echo "$out"; n=$(echo "$out" | count_lines); HIGH=$((HIGH + n)); TOTAL=$((TOTAL + n)); }
}

check_trackers() {
  echo "== trackers: analytics, pixels, ad and crash SDKs (must be consent-gated)"
  local re='gtag\(|googletagmanager\.com|google-analytics\.com|fbq\(|facebook\.net/.*fbevents|analytics\.tiktok\.com|snap\.licdn\.com|px\.ads\.linkedin|static\.ads-twitter|hs-scripts|segment\.com/analytics|mixpanel|amplitude|FirebaseAnalytics|firebase-analytics|firebase-crashlytics|play-services-ads|com\.google\.android\.gms\.ads|AdMob|facebook-android-sdk|posthog'
  out=$(scan_pattern MEDIUM trackers "$re" "${EXCL_BUILD[@]}")
  [ -n "$out" ] && { echo "$out"; TOTAL=$((TOTAL + $(echo "$out" | count_lines))); }
}

secret_regex='AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|sk_live_[0-9A-Za-z]{16,}|rk_live_[0-9A-Za-z]{16,}|APP_USR-[0-9A-Za-z-]{20,}|EAA[0-9A-Za-z]{30,}|sk-(proj|svcacct|admin)-[0-9A-Za-z_-]{20,}|ghp_[0-9A-Za-z]{30,}|github_pat_[0-9A-Za-z_]{40,}|xox[baprs]-[0-9A-Za-z-]{10,}|sk-ant-[0-9A-Za-z_-]{20,}|sk-[0-9A-Za-z]{32,}|-----BEGIN (RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----|(postgres|postgresql|mysql|mongodb(\+srv)?|redis|amqp)://[^:/ @]+:[^@ ]{3,}@|(password|passwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token|client[_-]?secret)[\"'"'"' ]*[:=][\"'"'"' ]*[A-Za-z0-9/+_=.-]{12,}'

check_secrets() {
  echo "== secrets: working tree (candidates; redact before sharing this output)"
  out=$(grep -rInEi "${EXCL_DIRS[@]}" "${EXCL_FILES[@]}" "${EXCL_BUILD[@]}" --exclude=.env.example --exclude=*.example --exclude=*.sample -e "$secret_regex" "$TARGET" 2>/dev/null | grep -viE 'your[_-]?(key|token|secret|password)|changeme|placeholder|example|xxxx|<[a-z_ -]+>|\$\{|process\.env|env\(|getenv|config\(' | sed -E 's/(:[0-9]+:).{0,60}(.{0,6}).*/\1 [match redacted]/' | head -200)
  [ -n "$out" ] && { echo "$out" | while IFS= read -r l; do printf '[HIGH] %-12s %s\n' secrets "$l"; done; n=$(echo "$out" | count_lines); HIGH=$((HIGH + n)); TOTAL=$((TOTAL + n)); }
  if [ "$HISTORY" -eq 1 ] && [ -d "$TARGET/.git" ]; then
    echo "== secrets: git history (bounded to the last 2000 commits; lines redacted)"
    out=$(cd "$TARGET" && git log -p -n 2000 --all 2>/dev/null | grep -E '^\+' | grep -E "$secret_regex" | grep -viE 'your[_-]?(key|token|secret)|changeme|example|placeholder|process\.env|getenv' | sed -E 's/^\+(.{0,10}).*/+\1 [match redacted]/' | head -50)
    [ -n "$out" ] && { echo "$out" | while IFS= read -r l; do printf '[HIGH] %-12s history: %s\n' secrets "$l"; done; n=$(echo "$out" | count_lines); HIGH=$((HIGH + n)); TOTAL=$((TOTAL + n)); echo "   -> ROTATE any real credential found, then clean history. Prefer: gitleaks detect / trufflehog for exact commits."; }
  fi
}

check_envleak() {
  echo "== envleak: env files, public-prefixed secrets, Docker and Laravel handling"
  if [ -d "$TARGET/.git" ]; then
    out=$(cd "$TARGET" && git ls-files 2>/dev/null | grep -E '(^|/)\.env($|\.)' | grep -vE '\.(example|sample|dist|template)$')
    [ -n "$out" ] && { echo "$out" | while IFS= read -r f; do printf '[HIGH] %-12s env file is tracked by git: %s\n' envleak "$f"; done; n=$(echo "$out" | count_lines); HIGH=$((HIGH + n)); TOTAL=$((TOTAL + n)); }
  fi
  if [ -f "$TARGET/.gitignore" ]; then grep -qE '^\.env' "$TARGET/.gitignore" || { report HIGH envleak ".gitignore does not ignore .env files"; }; else report HIGH envleak "no .gitignore"; fi
  if [ -f "$TARGET/Dockerfile" ] || [ -f "$TARGET/docker-compose.yml" ] || [ -f "$TARGET/compose.yaml" ]; then
    { [ -f "$TARGET/.dockerignore" ] && grep -qE '^\.env' "$TARGET/.dockerignore"; } || report MEDIUM envleak ".dockerignore missing or does not exclude .env"
  fi
  scan_pattern HIGH envleak '(NEXT_PUBLIC|VITE|REACT_APP|EXPO_PUBLIC|NUXT_PUBLIC)_[A-Z0-9_]*(SECRET|PRIVATE|PASSWORD|TOKEN|SERVICE_ROLE)[A-Z0-9_]*' "${EXCL_BUILD[@]}"
  scan_pattern MEDIUM envleak '^\s*(ENV|ARG)\s+[A-Z0-9_]*(SECRET|PASSWORD|TOKEN|API_KEY|PRIVATE)[A-Z0-9_]*\s*=' --include=Dockerfile* --include=*.dockerfile
  if [ -d "$TARGET/app" ] || [ -d "$TARGET/config" ]; then
    grep -rIn "env(" "${EXCL_DIRS[@]}" --include=*.php "$TARGET/app" "$TARGET/routes" "$TARGET/resources" "$TARGET/database" 2>/dev/null | grep -v "config/" | head -20 | while IFS= read -r l; do printf '[MEDIUM] %-12s Laravel env() outside config/: %s\n' envleak "$(echo "$l" | cut -c1-160)"; done
  fi
  for d in .next/static dist build out; do
    [ -d "$TARGET/$d" ] && { out=$(grep -rIlEi "$secret_regex" "$TARGET/$d" 2>/dev/null | head -10); [ -n "$out" ] && echo "$out" | while IFS= read -r f; do printf '[HIGH] %-12s secret-like string in build output: %s\n' envleak "$f"; done; }
  done
}

check_sourcemaps() {
  echo "== sourcemaps: production maps and config"
  for d in .next/static dist build out public; do
    [ -d "$TARGET/$d" ] && find "$TARGET/$d" -name '*.map' 2>/dev/null | head -20 | while IFS= read -r f; do printf '[HIGH] %-12s source map in build output: %s\n' sourcemaps "$f"; done
  done
  scan_pattern HIGH sourcemaps 'productionBrowserSourceMaps[[:space:]]*:[[:space:]]*true|sourcemap[[:space:]]*:[[:space:]]*(true|.inline.|.hidden.)|devtool[[:space:]]*:[[:space:]]*.(source-map|eval-source-map|cheap)' "${EXCL_BUILD[@]}"
  for d in .next/static dist build out; do
    [ -d "$TARGET/$d" ] && grep -rIl 'sourceMappingURL=' "$TARGET/$d" 2>/dev/null | head -5 | while IFS= read -r f; do printf '[MEDIUM] %-12s sourceMappingURL comment in: %s\n' sourcemaps "$f"; done
  done
}

check_ratelimit() {
  echo "== ratelimit: limiter usage and auth routes"
  hits=$(grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'throttle|RateLimiter::for|express-rate-limit|rate-limit-redis|@upstash/ratelimit|rateLimit|ratelimit|Limit::per' "$TARGET" 2>/dev/null | head -30)
  if [ -z "$hits" ]; then report HIGH ratelimit "no rate limiting library or middleware found"; else echo "$hits" | cut -c1-200 | while IFS= read -r l; do printf '[INFO] %-12s %s\n' ratelimit "$l"; done; fi
  echo "-- auth-like routes to verify against limiter coverage:"
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e "(login|register|signup|forgot|reset-password|verify|otp|two-factor|2fa|token|magic)" --include=*.php --include=*.ts --include=*.js --include=*.py --include=*.kt "$TARGET/routes" "$TARGET/app" "$TARGET/src" "$TARGET/pages" 2>/dev/null | grep -iE "route|router|get\(|post\(|app\.(get|post)|export (async )?function (GET|POST)" | head -30 | cut -c1-200 | while IFS= read -r l; do printf '[INFO] %-12s %s\n' ratelimit "$l"; done
}

check_unsubscribe() {
  echo "== unsubscribe: mail templates and sending code"
  mail_code=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'Mail::|Mailable|Notification|nodemailer|sendgrid|mailgun|postmark|resend|ses\.send|SendEmail|smtp' "$TARGET" 2>/dev/null | head -20)
  if [ -z "$mail_code" ]; then echo "[INFO] unsubscribe  no email sending code detected"; return; fi
  echo "$mail_code" | while IFS= read -r f; do printf '[INFO] %-12s mail code: %s\n' unsubscribe "$f"; done
  grep -rIqiE "${EXCL_DIRS[@]}" -e 'unsubscribe|darse de baja|cancelar suscripci' "$TARGET" 2>/dev/null || report HIGH unsubscribe "email sending found but no unsubscribe text or route anywhere"
  grep -rIqE "${EXCL_DIRS[@]}" -e 'List-Unsubscribe' "$TARGET" 2>/dev/null || report MEDIUM unsubscribe "no List-Unsubscribe header found (needed for marketing mail)"
  grep -rIqiE "${EXCL_DIRS[@]}" -e 'suppress|unsubscribed_at|email_optout|opt_out|optout' "$TARGET" 2>/dev/null || report MEDIUM unsubscribe "no suppression list or opt-out flag found"
}

check_agegate() {
  echo "== agegate: sign-up entry points and age handling"
  entry=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'register|signup|sign-up|createUser|Registered|onboarding' --include=*.php --include=*.ts --include=*.tsx --include=*.js --include=*.vue --include=*.kt --include=*.py "$TARGET" 2>/dev/null | head -15)
  [ -z "$entry" ] && { echo "[INFO] agegate      no sign-up code detected"; return; }
  echo "$entry" | while IFS= read -r f; do printf '[INFO] %-12s sign-up related: %s\n' agegate "$f"; done
  grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'birth|dob|date_of_birth|age_gate|agegate|is_adult|over_?1[348]|min_age|ageverif|age_verified' "$TARGET" 2>/dev/null || report HIGH agegate "sign-up exists but no age screen keywords found"
  grep -rIqiE "${EXCL_DIRS[@]}" -e 'play-services-ads|AdMob|tagForChildDirected|tagForUnderAge' "$TARGET" 2>/dev/null && report MEDIUM agegate "ad SDK present: verify child-directed and under-age flags follow the age gate"
}

check_dmca() {
  echo "== dmca: user content features and takedown page"
  ugc=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'multer|formidable|busboy|Storage::put|Storage::disk|putObject|createPresigned|getSignedUrl|UploadedFile|<input[^>]*type=.file|FileField|ImageField' "$TARGET" 2>/dev/null | head -15)
  [ -z "$ugc" ] && { echo "[INFO] dmca         no upload or user-content code detected (DMCA agent likely not needed; confirm)"; return; }
  echo "$ugc" | while IFS= read -r f; do printf '[INFO] %-12s upload code: %s\n' dmca "$f"; done
  grep -rIqiE "${EXCL_DIRS[@]}" -e 'dmca|designated agent|takedown|copyright agent|notice and takedown' "$TARGET" 2>/dev/null || report HIGH dmca "uploads exist but no DMCA or takedown page or workflow found"
}

check_headers() {
  local url="$TARGET"; case "$url" in http*) ;; *) echo "headers: pass a URL, e.g. scan.sh headers https://example.com"; return ;; esac
  echo "== headers: $url"
  hdr=$(curl -sIL --max-time 15 "$url" 2>/dev/null | tr -d '\r')
  [ -z "$hdr" ] && { report HIGH headers "no response from $url"; return; }
  for h in strict-transport-security content-security-policy x-content-type-options referrer-policy permissions-policy cross-origin-opener-policy; do
    echo "$hdr" | grep -qi "^$h:" || report HIGH headers "missing header: $h"
  done
  echo "$hdr" | grep -qiE '^(server|x-powered-by):.*[0-9]' && report MEDIUM headers "version disclosure: $(echo "$hdr" | grep -iE '^(server|x-powered-by):' | head -2 | tr '\n' ' ')"
  echo "$hdr" | grep -qi '^access-control-allow-origin: \*' && report MEDIUM headers "CORS wildcard on the main document (check credentials usage)"
  code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 15 -H 'Origin: https://evil.example' "$url" 2>/dev/null)
  curl -sI --max-time 15 -H 'Origin: https://evil.example' "$url" 2>/dev/null | grep -qi 'access-control-allow-origin: https://evil.example' && report HIGH headers "CORS reflects arbitrary Origin"
  echo "[INFO] headers      status for hostile-origin request: $code"
}

check_debugroutes() {
  local url="${TARGET%/}"; case "$url" in http*) ;; *) echo "debugroutes: pass a base URL, e.g. scan.sh debugroutes https://example.com"; return ;; esac
  echo "== debugroutes: probing risky paths on $url (expect 401, 403 or 404)"
  for p in /.env /.git/config /.git/HEAD /phpinfo.php /info.php /telescope /horizon /_ignition/health-check /_debugbar/open /_profiler /actuator /actuator/env /swagger /swagger-ui /swagger.json /api-docs /openapi.json /docs /redoc /graphql /graphiql /server-status /metrics /backup.sql /dump.sql /storage/logs/laravel.log /composer.json /package.json /docker-compose.yml /.DS_Store /wp-admin /admin /dashboard; do
    code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$url$p" 2>/dev/null)
    case "$code" in
      200) sev=HIGH ;;
      301|302|307|308) sev=INFO ;;
      *) continue ;;
    esac
    report "$sev" debugroutes "$p -> $code"
  done
}

check_compose() {
  echo "== compose: shared-host conventions (collisions, published ports, naming, secrets)"
  files=$(find "$TARGET" -maxdepth 3 \( -name 'docker-compose*.yml' -o -name 'docker-compose*.yaml' -o -name 'compose*.yml' -o -name 'compose*.yaml' \) -not -path '*/node_modules/*' -not -path '*/vendor/*' 2>/dev/null)
  [ -z "$files" ] && { echo "[INFO] compose      no compose files found"; return; }
  for f in $files; do
    base=$(basename "$f")
    grep -nE '^\s*container_name\s*:' "$f" | head -5 | while IFS= read -r l; do printf '[HIGH] %-12s %s: container_name collides across projects: %s\n' compose "$f" "$l"; done
    grep -qE '^name\s*:' "$f" || report MEDIUM compose "$f: no top-level 'name:' (project name derives from the directory and can collide)"
    grep -nE 'docker\.sock' "$f" | head -3 | while IFS= read -r l; do printf '[HIGH] %-12s %s: docker socket mounted: %s\n' compose "$f" "$l"; done
    grep -nE '^\s*(privileged\s*:\s*true|network_mode\s*:\s*.?host)' "$f" | head -3 | while IFS= read -r l; do printf '[HIGH] %-12s %s: privileged or host networking: %s\n' compose "$f" "$l"; done
    grep -nE 'image\s*:\s*[^ ]+:latest\b|image\s*:\s*[a-z0-9./_-]+\s*$' "$f" | head -5 | while IFS= read -r l; do printf '[MEDIUM] %-12s %s: unpinned image tag: %s\n' compose "$f" "$l"; done
    case "$base" in
      *prod*|*production*|*staging*)
        grep -nE '^\s*ports\s*:' "$f" | head -5 | while IFS= read -r l; do printf '[HIGH] %-12s %s: production compose publishes ports (only the edge proxy should): %s\n' compose "$f" "$l"; done
        grep -qE 'traefik\.enable|VIRTUAL_HOST|caddy' "$f" || report MEDIUM compose "$f: no edge-proxy routing labels found"
        ;;
      *)
        # dev: databases, caches and admin panels must bind to loopback
        awk '/^[ \t]*-?[ \t]*"?[0-9${}:-]+:(3306|5432|6379|27017|11211|1025|8025|9000|9001)"?[ \t]*$/ {print FILENAME": "NR": "$0}' "$f" | grep -vE '127\.0\.0\.1|localhost' | head -5 | while IFS= read -r l; do printf '[HIGH] %-12s dev port not bound to loopback (Docker bypasses host firewalls): %s\n' compose "$l"; done
        ;;
    esac
  done
  if [ -f "$TARGET/.dockerignore" ]; then
    grep -qE '^\.env' "$TARGET/.dockerignore" || report HIGH compose ".dockerignore does not exclude .env files"
  else
    report MEDIUM compose "no .dockerignore (build context may include secrets, .git and dependencies)"
  fi
}

check_origin() {
  # Usage: scan.sh origin <https://host[:port]/path> <origin-ip>
  local url="$TARGET" ip="$EXTRA"
  case "$url" in http*) ;; *) echo "origin: usage: scan.sh origin https://app.example.com <origin-ip>"; return ;; esac
  [ -z "$ip" ] && { echo "origin: missing origin IP (second argument)"; return; }
  host=$(echo "$url" | sed -E 's#^https?://([^/:]+).*#\1#')
  scheme=$(echo "$url" | sed -E 's#^(https?)://.*#\1#')
  port=$(echo "$url" | sed -E 's#^https?://[^/:]+:?([0-9]*).*#\1#'); [ -z "$port" ] && { [ "$scheme" = https ] && port=443 || port=80; }
  echo "== origin: direct access to $ip for host $host (expect 403 or 404, never 2xx)"
  code=$(curl -sk -o /dev/null -w '%{http_code}' --max-time 10 --resolve "$host:$port:$ip" "$scheme://$host:$port/" 2>/dev/null)
  case "$code" in
    2*) report HIGH origin "direct origin access succeeded ($code): the CDN or WAF can be bypassed" ;;
    000) echo "[INFO] origin       connection refused or timed out: origin not reachable directly (good)" ;;
    *) echo "[INFO] origin       direct access returned $code (refused or redirected)" ;;
  esac
  code=$(curl -sk -o /dev/null -w '%{http_code}' --max-time 10 --resolve "$host:$port:$ip" -H "Host: $host" "$scheme://$ip:$port/" 2>/dev/null)
  case "$code" in 2*) report HIGH origin "direct request by IP with Host header succeeded ($code)" ;; *) echo "[INFO] origin       IP plus Host header returned $code" ;; esac
  echo "-- note: this proves the allowlist layer only. Other tenants of the same CDN share its IP ranges: also verify the secret origin header or authenticated origin pulls (see container-vps-hardening)."
}

check_analytics() {
  echo "== analytics: Google Analytics and Tag Manager (consent defaults, legacy tags, duplicates, PII)"
  local re_ids='\bG-[A-Z0-9]{8,12}\b|\bGTM-[A-Z0-9]{5,8}\b|\bUA-[0-9]{4,10}-[0-9]{1,2}\b'
  ids=$(grep -rIhoE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e "$re_ids" "$TARGET" 2>/dev/null | sort -u)
  usage=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e "gtag\(|googletagmanager\.com|google-analytics\.com|analytics\.js|ga\(['\"]create" "$TARGET" 2>/dev/null | head -20)
  if [ -z "$ids$usage" ]; then echo "[INFO] analytics    no Google Analytics or Tag Manager code detected"; return; fi
  echo "$ids" | sed '/^$/d' | while IFS= read -r i; do printf '[INFO] %-12s id: %s\n' analytics "$i"; done
  echo "$ids" | grep -qE '^UA-' && report HIGH analytics "legacy Universal Analytics id (UA-...) found: it no longer collects data; remove it"
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e "analytics\.js|ga\(['\"]create" "$TARGET" 2>/dev/null && report HIGH analytics "legacy analytics.js or ga('create') code found"
  n=$(echo "$ids" | grep -cE '^G-' || true); [ "${n:-0}" -gt 1 ] && report MEDIUM analytics "more than one GA4 measurement id in the code: confirm one property per product and environment"
  if grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'googletagmanager\.com/gtag/js' "$TARGET" 2>/dev/null && grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'googletagmanager\.com/gtm\.js|GTM-[A-Z0-9]{5,8}' "$TARGET" 2>/dev/null; then
    report MEDIUM analytics "both gtag.js and a Tag Manager container are present: risk of duplicate collection"
  fi
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e "gtag\([[:space:]]*['\"]consent['\"][[:space:]]*,[[:space:]]*['\"]default" "$TARGET" 2>/dev/null || report HIGH analytics "no consent default found (gtag('consent','default',...)); if consent is handled in Tag Manager or a CMP, verify it there"
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'ad_user_data' "$TARGET" 2>/dev/null || report MEDIUM analytics "Consent Mode v2 signals (ad_user_data, ad_personalization) not found"
  scan_pattern HIGH analytics "gtag\([[:space:]]*['\"]event['\"].*(email|e-mail|phone|telefono|\brut\b|\bdni\b|full_?name|address)" "${EXCL_BUILD[@]}" | head -10
  scan_pattern HIGH analytics "user_id[[:space:]]*[:=].*(email|mail)" "${EXCL_BUILD[@]}" | head -5
  scan_pattern HIGH analytics "dataLayer\.push\(.*(email|phone|telefono)" "${EXCL_BUILD[@]}" | head -5
  scan_pattern MEDIUM analytics "page_location[[:space:]]*:[[:space:]]*(window\.)?location\.href" "${EXCL_BUILD[@]}" | head -5
  scan_pattern INFO analytics "anonymize_ip|allow_google_signals|allow_ad_personalization_signals" "${EXCL_BUILD[@]}" | head -5
}

check_adsense() {
  local re='adsbygoogle|pagead2\.googlesyndication\.com|ca-pub-[0-9]{8,}|google_ad_client'
  case "$TARGET" in
    http*)
      echo "== adsense: live ads.txt at $TARGET"
      base=$(echo "$TARGET" | sed -E 's#^(https?://[^/]+).*#\1#')
      out=$(curl -sIL --max-time 15 -w '%{http_code} %{content_type} redirects=%{num_redirects} %{url_effective}' -o /dev/null "$base/ads.txt" 2>/dev/null)
      [ -z "$out" ] && { report HIGH adsense "no response for $base/ads.txt"; return; }
      echo "[INFO] adsense      ads.txt: $out"
      code=$(echo "$out" | awk '{print $1}'); [ "$code" = 200 ] || report HIGH adsense "ads.txt did not return 200 ($code)"
      echo "$out" | grep -qi 'text/plain' || report MEDIUM adsense "ads.txt content type is not text/plain"
      body=$(curl -sL --max-time 15 "$base/ads.txt" 2>/dev/null)
      echo "$body" | grep -qE 'google\.com,[[:space:]]*pub-[0-9]+,[[:space:]]*DIRECT' || report HIGH adsense "ads.txt has no 'google.com, pub-..., DIRECT' line"
      echo "$body" | grep -q 'f08c47fec0942fa0' || report MEDIUM adsense "ads.txt Google line lacks the certification authority id f08c47fec0942fa0"
      return ;;
  esac
  echo "== adsense: AdSense code, ads.txt, consent platform, robots, non-content pages"
  files=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e "$re" "$TARGET" 2>/dev/null | head -30)
  [ -z "$files" ] && { echo "[INFO] adsense      no AdSense code detected"; return; }
  echo "$files" | while IFS= read -r f; do printf '[INFO] %-12s ad code in: %s\n' adsense "$f"; done
  adsfile=$(find "$TARGET" -maxdepth 4 -name ads.txt -not -path '*/node_modules/*' -not -path '*/vendor/*' 2>/dev/null | head -1)
  if [ -z "$adsfile" ]; then report HIGH adsense "ad code present but no ads.txt file found (serve it at the domain root)"
  else
    grep -qE 'google\.com,[[:space:]]*pub-[0-9]+,[[:space:]]*DIRECT' "$adsfile" || report HIGH adsense "$adsfile lacks the 'google.com, pub-..., DIRECT' line"
    grep -q 'f08c47fec0942fa0' "$adsfile" || report MEDIUM adsense "$adsfile lacks certification authority id f08c47fec0942fa0"
  fi
  grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'fundingchoices|googlefc|__tcfapi|cookiebot|didomi|onetrust|quantcast|usercentrics|iubenda|termly|sourcepoint|cookieyes|complianz' "$TARGET" 2>/dev/null || report HIGH adsense "no consent platform detected: personalized ads in the EEA, UK and Switzerland need a Google-certified TCF platform"
  for r in $(find "$TARGET" -maxdepth 4 \( -name robots.txt -o -name robots.ts \) -not -path '*/node_modules/*' 2>/dev/null); do
    grep -iA3 'Mediapartners-Google' "$r" 2>/dev/null | grep -qiE 'Disallow:[[:space:]]*/[[:space:]]*$' && report HIGH adsense "$r disallows the AdSense crawler (Mediapartners-Google)"
  done
  echo "$files" | grep -iE '(^|/)(404|not-found|error|login|signin|sign-in|register|signup|sign-up|dashboard|admin|checkout|thank|gracias)[^/]*$' | while IFS= read -r f; do printf '[HIGH] %-12s ad code on a likely non-content page: %s\n' adsense "$f"; done
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'data-adtest|adtest=on' "$TARGET" 2>/dev/null || echo "[INFO] adsense      no test-mode marker found: make sure dev and staging never load live ad units"
}

check_seo() {
  case "$TARGET" in
    http*)
      local url="${TARGET%/}"; base=$(echo "$url" | sed -E 's#^(https?://[^/]+).*#\1#')
      echo "== seo: live checks on $base"
      rb=$(curl -sL --max-time 15 -w '\n%{http_code}' "$base/robots.txt" 2>/dev/null); rcode=$(echo "$rb" | tail -1); rtxt=$(echo "$rb" | sed '$d')
      if [ "$rcode" != 200 ]; then report MEDIUM seo "robots.txt returned $rcode"; else
        echo "$rtxt" | awk 'BEGIN{ua=0} /^[Uu]ser-agent:[ \t]*\*/{ua=1;next} /^[Uu]ser-agent:/{ua=0} ua&&/^[Dd]isallow:[ \t]*\/[ \t\r]*$/{f=1} END{exit f?0:1}' && report HIGH seo "robots.txt contains 'Disallow: /' for all agents: the site is blocked from crawling"
        echo "$rtxt" | grep -qi '^sitemap:' || report MEDIUM seo "robots.txt does not declare a Sitemap"
      fi
      sm=$(curl -sL --max-time 20 -w '\n%{http_code}' "$base/sitemap.xml" 2>/dev/null); scode=$(echo "$sm" | tail -1); sbody=$(echo "$sm" | sed '$d')
      if [ "$scode" != 200 ]; then report MEDIUM seo "sitemap.xml returned $scode (check the sitemap declared in robots.txt)"; else
        n=$(echo "$sbody" | grep -o '<loc>' | wc -l); echo "[INFO] seo          sitemap.xml lists $n URLs"
        echo "$sbody" | grep -o '<loc>[^<]*</loc>' | sed -E 's#</?loc>##g' | head -5 | while IFS= read -r u; do c=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$u" 2>/dev/null); [ "$c" = 200 ] || printf '[MEDIUM] %-12s sitemap URL does not return 200 (%s): %s\n' seo "$c" "$u"; done
      fi
      hdr=$(curl -sIL --max-time 15 -w '\nredirects=%{num_redirects}' "$url/" 2>/dev/null | tr -d '\r')
      echo "$hdr" | grep -qi '^x-robots-tag:.*noindex' && report HIGH seo "home page sends X-Robots-Tag noindex"
      rd=$(echo "$hdr" | grep -o 'redirects=[0-9]*' | tail -1 | cut -d= -f2); [ "${rd:-0}" -gt 1 ] && report MEDIUM seo "home page needs $rd redirects (chain)"
      html=$(curl -sL --max-time 20 "$url/" 2>/dev/null)
      echo "$html" | grep -qiE '<meta[^>]+name=["'"'"']robots["'"'"'][^>]*noindex' && report HIGH seo "home page has a robots meta noindex"
      echo "$html" | grep -qi '<title>[^<]\+' || report MEDIUM seo "home page has no <title>"
      echo "$html" | grep -qiE '<meta[^>]+name=["'"'"']description' || report MEDIUM seo "home page has no meta description"
      echo "$html" | grep -qiE '<link[^>]+rel=["'"'"']canonical' || report MEDIUM seo "home page has no canonical link"
      h1=$(echo "$html" | grep -oi '<h1' | wc -l); [ "$h1" -eq 1 ] || report MEDIUM seo "home page has $h1 <h1> elements (expected 1)"
      echo "$html" | grep -qiE '<html[^>]+lang=' || report MEDIUM seo "home page <html> has no lang attribute"
      echo "$html" | grep -qiE '<meta[^>]+name=["'"'"']viewport' || report MEDIUM seo "home page has no viewport meta tag"
      echo "$html" | grep -qiE 'property=["'"'"']og:title' || echo "[INFO] seo          no Open Graph title on the home page"
      echo "$html" | grep -qi 'application/ld+json' || echo "[INFO] seo          no JSON-LD structured data on the home page"
      c404=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$base/this-page-should-not-exist-$(date +%s)" 2>/dev/null)
      case "$c404" in 404|410) echo "[INFO] seo          missing page returns $c404 (good)" ;; 200) report HIGH seo "missing page returns 200: soft 404" ;; *) echo "[INFO] seo          missing page returned $c404" ;; esac
      case "$base" in https://*) h="${base#https://}"; c=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "http://$h/" 2>/dev/null); case "$c" in 301|308) ;; 000) ;; *) report MEDIUM seo "http:// answers $c instead of a permanent redirect to https" ;; esac ;; esac
      return ;;
  esac
  echo "== seo: repository checks (robots, sitemap, noindex, canonical, rendering)"
  robots=$(find "$TARGET" -maxdepth 4 \( -name robots.txt -o -name 'robots.ts' -o -name 'robots.js' -o -name 'robots.php' \) -not -path '*/node_modules/*' -not -path '*/vendor/*' 2>/dev/null | head -5)
  if [ -z "$robots" ]; then report MEDIUM seo "no robots.txt (or robots route) found"; else
    for r in $(echo "$robots" | grep -E 'robots\.txt$'); do
      awk 'BEGIN{ua=0} /^[Uu]ser-agent:[ \t]*\*/{ua=1;next} /^[Uu]ser-agent:/{ua=0} ua&&/^[Dd]isallow:[ \t]*\/[ \t\r]*$/{f=1} END{exit f?0:1}' "$r" && report HIGH seo "$r disallows everything for all agents: make sure this file never ships to production"
      grep -qi '^sitemap:' "$r" || report MEDIUM seo "$r does not declare a Sitemap"
    done
  fi
  find "$TARGET" -maxdepth 4 \( -name 'sitemap*.xml' -o -name 'sitemap.ts' -o -name 'sitemap.js' -o -name 'sitemap.php' \) -not -path '*/node_modules/*' -not -path '*/vendor/*' 2>/dev/null | grep -q . || grep -rIqiE "${EXCL_DIRS[@]}" -e 'next-sitemap|laravel-sitemap|@astrojs/sitemap|sitemap\.xml' "$TARGET/package.json" "$TARGET/composer.json" 2>/dev/null || report MEDIUM seo "no sitemap file or generator found"
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" --exclude-dir=docs --exclude-dir=tests --exclude-dir=test -e 'noindex' "$TARGET" 2>/dev/null | cut -c1-200 | while IFS= read -r l; do
    case "$l" in
      *layout*|*head*|*app.blade*|*_document*|*index.html*|*template*) printf '[HIGH] %-12s noindex in a shared layout or base template (verify it is environment-gated): %s\n' seo "$l" ;;
      *) printf '[INFO] %-12s noindex usage (review that only private pages have it): %s\n' seo "$l" ;;
    esac
  done
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'rel=["'"'"']canonical|canonical[[:space:]]*:|alternates' "$TARGET" 2>/dev/null || report MEDIUM seo "no canonical link handling found"
  idx=$(find "$TARGET" -maxdepth 3 -name index.html -not -path '*/node_modules/*' -not -path '*/dist/*' -not -path '*/build/*' 2>/dev/null | head -3)
  for f in $idx; do
    grep -qiE '<meta[^>]+name=["'"'"']description' "$f" || report MEDIUM seo "$f has no meta description"
    grep -qiE '<html[^>]+lang=' "$f" || report MEDIUM seo "$f: <html> has no lang attribute"
    if grep -qiE '<div id=["'"'"'](root|app)["'"'"']' "$f" && ! grep -qE '"(next|nuxt|astro|@sveltejs/kit|@remix-run/[a-z]+|gatsby)"' "$TARGET/package.json" 2>/dev/null; then
      report MEDIUM seo "$f looks like a client-rendered SPA shell: verify rendered HTML with the URL Inspection live test, consider server rendering or prerendering for public pages"
    fi
  done
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'application/ld\+json' "$TARGET" 2>/dev/null || echo "[INFO] seo          no JSON-LD structured data found"
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'X-Robots-Tag' "$TARGET" 2>/dev/null || echo "[INFO] seo          no X-Robots-Tag usage found: confirm private areas and staging are protected another way"
}

TEST_FIND_ARGS=( \( -name '*.test.*' -o -name '*.spec.*' -o -name 'test_*.py' -o -name '*_test.py' -o -name '*_test.go' -o -name '*Test.php' -o -name '*Tests.php' -o -name '*Test.java' -o -name '*Tests.java' -o -name '*Test.kt' -o -name '*Tests.kt' -o -name '*Tests.cs' -o -name '*_spec.rb' -o -path '*/__tests__/*.*' \) -type f -not -path '*/node_modules/*' -not -path '*/vendor/*' -not -path '*/.git/*' -not -path '*/.agents/*' -not -path '*/.claude/*' -not -path '*/dist/*' -not -path '*/build/*' -not -path '*/.next/*' -not -path '*/coverage/*' )

# Rust keeps unit tests inside the source files, so they are found by attribute and not by file name.
check_tests_rust() {
  local rs=() f ni
  while IFS= read -r f; do rs+=("$f"); done < <(grep -rlE "${EXCL_DIRS[@]}" --exclude-dir=target --include='*.rs' -e '#\[([A-Za-z_]+::)*test\b|#\[(rstest|test_case)\b' "$TARGET" 2>/dev/null | sort)
  [ "${#rs[@]}" -eq 0 ] && return
  # Pass 1 collects every function that asserts, so a test that delegates to a helper is not reported.
  awk '
    function clean(x,   a, b) {
      if (raw) { a = index(x, "\"#"); if (!a) return ""; x = substr(x, a + 2); raw = 0 }
      while ((a = match(x, /r#+"/)) > 0) { b = index(substr(x, a + RLENGTH), "\"#"); if (!b) { x = substr(x, 1, a - 1) "\"\""; raw = 1; break } x = substr(x, 1, a - 1) "\"\"" substr(x, a + RLENGTH + b + 1) }
      gsub(/\\\\/, "", x); gsub(/\\"/, "", x); gsub(/\047(\\.|[^\047\\])\047/, "0", x)
      gsub(/"[^"]*"/, "\"\"", x); sub(/\/\/.*/, "", x); return x }
    function out(sev, msg) { printf "[%s] %-12s %s: %s:%d: %s\n", sev, "tests", msg, FILENAME, line, name }
    function finish(   h, i, k, w, all, weak, rest) {
      if (body ~ /(assert[a-z_]*!|panic!|unreachable!|insta::)/) asserts = 1; else asserts = 0
      if (pass == 1) { if (asserts) helper[name] = 1; return }
      if (!istest) return
      ntests++
      if (!asserts && !panics) { k = split(body, w, /[^A-Za-z0-9_]+/); for (i = 1; i <= k; i++) if (w[i] != name && (w[i] in helper)) h = 1
        if (!h) out("HIGH", "test without any assertion (it only proves that nothing panics)") }
      if (taut) out("HIGH", "tautological assertion (verifies nothing)")
      rest = body; all = gsub(/assert[a-z_]*!/, "&", rest); weak = gsub(/assert!\([^;]*\.is_(ok|some)\(\)[ ]*(,[^;]*)?\)[ ]*;/, "&", rest)
      if (all > 0 && all == weak) out("MEDIUM", "test with only weak assertions (is_ok, is_some)")
      if (body ~ /[^A-Za-z0-9_]return;/) out("MEDIUM", "early return in a test (it can pass without asserting)")
      if (body ~ /if let (Ok|Some|Err)\([^)]*\) = [^{]*\{[^}]*assert/) out("MEDIUM", "conditional assertion (it may never run)")
      if (body ~ /[^A-Za-z0-9_]sleep\(/) out("MEDIUM", "fixed sleep in a test (flaky and slow)") }
    FNR == 1 { if (FILENAME == first) pass = 2; else if (NR == 1) { pass = 1; first = FILENAME } infn = 0; raw = 0; attr = 0; attrpanic = 0; ign = "" }
    {
      orig = $0; x = clean($0)
      if (!infn) {
        if (x ~ /#\[([A-Za-z_]+::)*test([ (\]]|$)|#\[(rstest|test_case)/) attr = 1
        if (x ~ /should_panic/) attrpanic = 1
        if (x ~ /#\[ignore/) ign = (orig ~ /#\[ignore *= *"[^"]+"/) ? "reason" : "none"
        if (match(x, /(^|[^A-Za-z0-9_])fn +[A-Za-z0-9_]+/)) {
          name = substr(x, RSTART, RLENGTH); sub(/.*fn +/, "", name); line = FNR; istest = attr; panics = attrpanic; body = ""; depth = 0; seen = 0; taut = 0; infn = 1
          if (pass == 2 && istest && ign != "") { nign++; out("MEDIUM", ign == "none" ? "ignored test without a reason" : "ignored test (needs an owner and expiry)") }
          attr = 0; attrpanic = 0; ign = ""; x = substr(x, RSTART) }
        else next }
      if (x ~ /assert!\( *true *[,)]/) taut = 1
      if (match(x, /assert_eq!\( *[A-Za-z0-9_.]+ *, *[A-Za-z0-9_.]+ *[,)]/)) { t = substr(x, RSTART, RLENGTH); gsub(/assert_eq!\(|[ )]/, "", t); split(t, p, ","); if (p[1] == p[2]) taut = 1 }
      body = body " " x
      for (i = 1; i <= length(x); i++) { c = substr(x, i, 1); if (c == "{") { depth++; seen = 1 } else if (c == "}") { depth--; if (seen && depth == 0) { finish(); infn = 0; break } } else if (c == ";" && !seen) { infn = 0; break } }
    }
    END { printf "[INFO] tests        Rust tests: %d, ignored: %d\n", ntests, nign }' "${rs[@]}" "${rs[@]}"
}

check_tests() {
  echo "== tests: fake-test smells and test-configuration integrity (heuristic; triage every finding)"
  files=$(find "$TARGET" "${TEST_FIND_ARGS[@]}" 2>/dev/null)
  nfiles=$(echo "$files" | grep -c . || true)
  echo "[INFO] tests        test files found: $nfiles (Rust is counted apart)"
  check_tests_rust
  cfg=$(find "$TARGET" -maxdepth 3 \( -name 'jest.config.*' -o -name 'vitest.config.*' -o -name 'pytest.ini' -o -name 'tox.ini' -o -name 'setup.cfg' -o -name 'pyproject.toml' -o -name '.coveragerc' -o -name 'phpunit.xml*' -o -name 'package.json' -o -name 'build.gradle*' -o -name 'pom.xml' \) -not -path '*/node_modules/*' -not -path '*/vendor/*' 2>/dev/null)
  if [ "$nfiles" -eq 0 ]; then
    [ -n "$cfg" ] && grep -qE '"(jest|vitest|mocha)"|pytest|phpunit|junit' $cfg 2>/dev/null </dev/null && report HIGH tests "a test runner is configured but no test files were found (a run would execute zero tests)"
  fi
  [ "$nfiles" -eq 0 ] && return
  # --- focused and skipped tests
  echo "$files" | xargs grep -nE '\b(it|test|describe)\.only\(|\b(fit|fdescribe)\(' 2>/dev/null | head -20 | while IFS= read -r l; do printf '[HIGH] %-12s focused test (the rest of the suite is silently not run): %s\n' tests "$(echo "$l" | cut -c1-170)"; done
  skips=$(echo "$files" | xargs grep -nE '\.skip\(|\bxit\(|\bxdescribe\(|\bxtest\(|\.todo\(|@Ignore\b|@Disabled\b|pytest\.mark\.(skip|xfail)|@unittest\.skip|self\.skipTest|markTestSkipped|markTestIncomplete|->skip\(|\bt\.Skip\(|#\[ignore\]' 2>/dev/null)
  ns=$(echo "$skips" | grep -c . || true)
  [ "$ns" -gt 0 ] && { echo "$skips" | head -15 | while IFS= read -r l; do printf '[MEDIUM] %-12s skipped or disabled test (needs a tracked reason, owner and expiry): %s\n' tests "$(echo "$l" | cut -c1-170)"; done; echo "[INFO] tests        skipped or disabled tests: $ns"; }
  # --- tautologies (one grep per pattern: back-references stay simple and errors are not hidden)
  { echo "$files" | xargs grep -nE "expect\((true|false|null|[0-9]+|'[^']*'|\"[^\"]*\")\)\.(toBe|toEqual|toStrictEqual)\(\1\)" 2>/dev/null
    echo "$files" | xargs grep -nE "expect\(([A-Za-z_][A-Za-z0-9_.]*)\)\.(toBe|toEqual|toStrictEqual)\(\1\)" 2>/dev/null
    echo "$files" | xargs grep -nE "expect\(true\)\.toBeTruthy\(\)|expect\(false\)\.toBeFalsy\(\)" 2>/dev/null
    echo "$files" | xargs grep -nE "^[[:space:]]*assert[[:space:]]+True[[:space:]]*$|^[[:space:]]*assert[[:space:]]+1[[:space:]]*==[[:space:]]*1[[:space:]]*$" 2>/dev/null
    echo "$files" | xargs grep -nE "^[[:space:]]*assert[[:space:]]+([A-Za-z0-9_.]+)[[:space:]]*==[[:space:]]*\1[[:space:]]*$" 2>/dev/null
    echo "$files" | xargs grep -nE "assertTrue\((true|True)\)|assertFalse\((false|False)\)|assertThat\(true\)|assertEquals?\(true,[[:space:]]*true\)" 2>/dev/null
    echo "$files" | xargs grep -nE "assertEquals?\(([A-Za-z0-9_.\"']+),[[:space:]]*\1\)" 2>/dev/null
    echo "$files" | xargs grep -nE "assertSame\(([A-Za-z0-9_.\"'$]+),[[:space:]]*\1\)" 2>/dev/null
  } | sort -u | head -20 | while IFS= read -r l; do printf '[HIGH] %-12s tautological assertion (verifies nothing): %s\n' tests "$(echo "$l" | cut -c1-170)"; done
  # --- promise assertions not awaited
  echo "$files" | xargs grep -nE '\.(resolves|rejects)\.' 2>/dev/null | grep -vE '\b(await|return)\b' | head -10 | while IFS= read -r l; do printf '[HIGH] %-12s promise assertion neither awaited nor returned (always passes): %s\n' tests "$(echo "$l" | cut -c1-170)"; done
  # --- swallowed errors
  echo "$files" | xargs grep -nE 'catch[[:space:]]*(\([^)]*\))?[[:space:]]*\{[[:space:]]*\}|except[^:]*:[[:space:]]*pass[[:space:]]*$' 2>/dev/null | head -10 | while IFS= read -r l; do printf '[MEDIUM] %-12s exception swallowed in a test (failures can vanish): %s\n' tests "$(echo "$l" | cut -c1-170)"; done
  # --- tests without assertions, conditional assertions, mock-only files
  for f in $files; do
    awk -v F="$f" '
      function flush(){
        if (name!="" && cnt==0) printf "[HIGH] %-12s test without any assertion (verify it does not assert through a helper): %s:%d: %s\n", "tests", F, line, name
        else if (name!="" && strong==0) printf "[MEDIUM] %-12s test with only weak assertions (defined, truthy, not-null): %s:%d: %s\n", "tests", F, line, name
        name=""; cnt=0; strong=0 }
      function clean(x){ gsub(/\047[^\047]*\047|"[^"]*"/,"",x); gsub(/(def|function|func)[ ]+[Tt]est[A-Za-z0-9_]*/,"",x); return x }
      function asserts(x){ x=clean(x); return x ~ /expect\(|expect\.assertions|assert[A-Za-z_.]*[ (]|[ .]should[ .(]|pytest\.raises|pytest\.warns|self\.assert|->assert|->expect|\$this->expect|->toBe|->toEqual|->toThrow|Assertions\.|assertThat|assertThrows|verify\(|t\.(Error|Fatal|Fail)|require\.|\.toThrow|\.toMatch|\.toContain|\.toHaveLength|\.toHaveBeenCalled/ }
      function weak(x){ x=clean(x); return x ~ /toBeDefined\(\)|toBeTruthy\(\)|toBeFalsy\(\)|expect\.anything\(\)|not\.toBeNull\(\)|assertNotNull\(|assertIsNotNone/ }
      function count(x){ if (asserts(x)) { cnt++; if (!weak(x)) strong++ } }
      /^[ \t]*(it|test)(\.each\(.*\))?\(|^[ \t]*(async[ ]+)?def test_|^[ \t]*(public[ ]+)?function test[A-Za-z0-9_]*\(|^[ \t]*@Test|^[ \t]*func Test[A-Za-z0-9_]*\(/ { flush(); name=$0; gsub(/^[ \t]+/,"",name); name=substr(name,1,70); line=NR; cnt=0; strong=0; count($0); next }
      /^[ \t]*(describe|context)\(/ { flush(); next }
      name!="" { count($0) }
      END { flush() }' "$f" 2>/dev/null
    awk -v F="$f" '/^[ \t]*if[ \t]*\(.*\)[ \t]*\{?[ \t]*$/ {p=NR; next} p && NR==p+1 && /expect\(|assert/ { printf "[MEDIUM] %-12s conditional assertion (it may never run): %s:%d\n", "tests", F, NR; p=0; next } {p=0}' "$f" 2>/dev/null
    inter=$(grep -cE 'toHaveBeenCalled|toHaveBeenCalledWith|assert_called|\bverify\(|shouldReceive|expects\(\$this->(once|exactly|atLeastOnce)' "$f" 2>/dev/null || true)
    outc=$(grep -cE 'toBe\(|toEqual|toStrictEqual|toThrow|toMatch|toContain|toHaveLength|assertEquals?|assertSame|assertEqual|assert .*==|assertThat|assertThrows|assertCount|assertStringContains' "$f" 2>/dev/null || true)
    [ "${inter:-0}" -gt 0 ] && [ "${outc:-0}" -eq 0 ] && printf '[MEDIUM] %-12s only asserts on mocks, never on outcomes: %s\n' tests "$f"
  done
  weak=$(echo "$files" | xargs grep -cE 'toBeDefined\(\)|toBeTruthy\(\)|toBeFalsy\(\)|expect\.anything\(\)|not\.toBeNull\(\)|assertNotNull\(|assertIsNotNone' 2>/dev/null | awk -F: '{s+=$2} END{print s+0}')
  [ "${weak:-0}" -gt 0 ] && echo "[INFO] tests        weak matchers (defined, truthy, anything, not-null): $weak occurrences: confirm each test also asserts an exact value"
  # --- snapshots
  snaps=$(echo "$files" | xargs grep -cE 'toMatchSnapshot|toMatchInlineSnapshot|assertMatchesSnapshot|approvals|toMatchFileSnapshot' 2>/dev/null | awk -F: '{s+=$2} END{print s+0}')
  [ "${snaps:-0}" -gt 0 ] && echo "[INFO] tests        snapshot assertions: $snaps (updates must be reviewed line by line, never regenerated blindly)"
  # --- sleeps and real network
  sl=$(echo "$files" | xargs grep -nE 'setTimeout\(|\bsleep\(|Thread\.sleep|time\.sleep|usleep\(' 2>/dev/null | wc -l | tr -d ' ')
  [ "${sl:-0}" -gt 0 ] && echo "[MEDIUM] tests        fixed sleeps in tests ($sl): flaky and slow; use injected clocks or polling with a timeout"
  net=$(echo "$files" | xargs grep -nE 'https?://' 2>/dev/null | grep -vE 'localhost|127\.0\.0\.1|example\.(com|org|net)|schemas?\.|w3\.org|json-schema|github\.com|\.test|//[[:space:]]' | wc -l | tr -d ' ')
  [ "${net:-0}" -gt 0 ] && echo "[INFO] tests        URLs to real hosts in tests ($net): unit tests must be hermetic (no real network)"
  # --- production code that detects test execution
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" --exclude-dir=tests --exclude-dir=test --exclude-dir=__tests__ --exclude-dir=spec --exclude='*.test.*' --exclude='*.spec.*' --exclude='test_*' --exclude='*Test.*' --exclude='*_test.*' -e "NODE_ENV[[:space:]]*={2,3}[[:space:]]*['\"]test['\"]|JEST_WORKER_ID|VITEST|PYTEST_CURRENT_TEST|APP_ENV[[:space:]]*={2,3}[[:space:]]*['\"]testing['\"]|environment\(['\"]testing['\"]\)|isRunningUnitTests|RUNNING_UNDER_TEST|under_test" "$TARGET" 2>/dev/null | head -10 | cut -c1-190 | while IFS= read -r l; do printf '[HIGH] %-12s production code branches on test execution (must never change business behavior): %s\n' tests "$l"; done
  # --- coverage gaming and thresholds
  ign=$(grep -rIE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e 'istanbul ignore|c8 ignore|v8 ignore|pragma: no cover|@codeCoverageIgnore|nocov' "$TARGET" 2>/dev/null | wc -l | tr -d ' ')
  [ "${ign:-0}" -gt 0 ] && echo "[INFO] tests        coverage ignore markers: $ign (each needs a reason; the count must not grow silently)"
  for c in $cfg; do
    grep -nE '(statements|branches|functions|lines)"?[[:space:]]*:[[:space:]]*([0-9]|[1-3][0-9]|4[0-9])\b|fail_under[[:space:]]*=[[:space:]]*([0-9]|[1-3][0-9]|4[0-9])\b|--cov-fail-under=([0-9]|[1-3][0-9]|4[0-9])\b' "$c" 2>/dev/null | head -3 | while IFS= read -r l; do printf '[MEDIUM] %-12s very low coverage threshold in %s: %s\n' tests "$c" "$(echo "$l" | cut -c1-120)"; done
    grep -nE 'passWithNoTests|testPathIgnorePatterns|--allow-empty' "$c" 2>/dev/null | head -3 | while IFS= read -r l; do printf '[MEDIUM] %-12s test discovery weakening in %s (zero tests can pass or tests are ignored): %s\n' tests "$c" "$(echo "$l" | cut -c1-120)"; done
    grep -nE '(-u|--updateSnapshot|--update-snapshots?)\b' "$c" 2>/dev/null | head -2 | while IFS= read -r l; do printf '[MEDIUM] %-12s snapshot auto-update in a script (%s): %s\n' tests "$c" "$(echo "$l" | cut -c1-120)"; done
  done
  # --- CI integrity
  ci=$(find "$TARGET" -maxdepth 4 \( -path '*/.github/workflows/*.yml' -o -path '*/.github/workflows/*.yaml' -o -name '.gitlab-ci.yml' -o -name 'azure-pipelines.yml' -o -name 'Jenkinsfile' -o -path '*/.circleci/config.yml' -o -name 'bitbucket-pipelines.yml' \) -not -path '*/node_modules/*' 2>/dev/null)
  if [ -n "$ci" ]; then
    grep -qiE 'npm (run )?test|pnpm (run )?test|yarn test|jest|vitest|pytest|phpunit|pest|go test|cargo test|mvn[^|]* test|mvn[^|]* verify|gradle[^|]* (test|check)|dotnet test|rspec|unittest' $ci 2>/dev/null || report HIGH tests "CI configuration found but it contains no test command"
    grep -nE 'continue-on-error:[[:space:]]*true|allow_failure:[[:space:]]*true' $ci 2>/dev/null </dev/null | head -5 | while IFS= read -r l; do printf '[MEDIUM] %-12s CI step allowed to fail (confirm it is not a test or gate step): %s\n' tests "$(echo "$l" | cut -c1-160)"; done
    grep -nE '(npm|pnpm|yarn|jest|vitest|pytest|phpunit|pest|go test|cargo test|mvn|gradle|dotnet test)[^#]*\|\|[[:space:]]*(true|exit 0|:)' $ci 2>/dev/null | head -5 | while IFS= read -r l; do printf '[HIGH] %-12s test command forced to succeed with || true: %s\n' tests "$(echo "$l" | cut -c1-160)"; done
    grep -nE 'retries|--retries|retryTimes|--reruns|rerun-failures|flaky' $ci 2>/dev/null | head -3 | while IFS= read -r l; do printf '[MEDIUM] %-12s automatic retries in CI (they hide flaky tests unless counted and reported): %s\n' tests "$(echo "$l" | cut -c1-160)"; done
    grep -qiE 'junit|--junitxml|--log-junit|cobertura|lcov|jacoco|upload-artifact|publish.*test|test-results' $ci 2>/dev/null || report MEDIUM tests "CI runs tests but publishes no machine-readable results or coverage artifacts (JUnit XML, coverage report)"
  fi
  # --- one-line summary
  nt=$(for f in $files; do grep -cE '^[ \t]*(it|test)(\.each\(.*\))?\(|^[ \t]*(async[ ]+)?def test_|function test[A-Za-z0-9_]*\(|^[ \t]*@Test|^[ \t]*func Test' "$f" 2>/dev/null || true; done | awk '{s+=$1} END{print s+0}')
  echo "[INFO] tests        approximate tests: $nt, skipped or disabled: ${ns:-0}"
}

check_traceability() {
  echo "== traceability: requirement IDs vs tests (heuristic matrix)"
  local re='\b(FR|NFR|US|AC|REQ|UC)-[0-9]{1,4}\b'
  if [ -n "$EXTRA" ]; then reqsrc="$EXTRA"
  else reqsrc=$(find "$TARGET" -maxdepth 4 \( -ipath '*docs*' -o -ipath '*specs*' -o -ipath '*requirements*' \) -type f \( -iname '*requirement*' -o -iname '*spec*' -o -iname '*acceptance*' -o -iname '*user-stor*' -o -iname '*story*' \) -not -path '*/node_modules/*' 2>/dev/null); fi
  [ -z "$reqsrc" ] && { echo "[INFO] traceability  no requirements document found (pass a path as the second argument)"; return; }
  defined=$(grep -rhoE "$re" $reqsrc 2>/dev/null | sort -u)
  files=$(find "$TARGET" "${TEST_FIND_ARGS[@]}" 2>/dev/null)
  referenced=$(echo "$files" | xargs grep -hoE "$re" 2>/dev/null | sort -u)
  nd=$(echo "$defined" | grep -c . || true); nr=$(echo "$referenced" | grep -c . || true)
  echo "[INFO] traceability  requirement IDs defined: $nd, referenced by tests: $nr"
  [ "$nd" -eq 0 ] && { report MEDIUM traceability "no requirement IDs (FR-, NFR-, US-, AC-, REQ-, UC-) found in the requirements documents"; return; }
  unc=$(comm -23 <(echo "$defined") <(echo "$referenced"))
  orph=$(comm -13 <(echo "$defined") <(echo "$referenced"))
  echo "$unc" | sed '/^$/d' | head -30 | while IFS= read -r i; do printf '[MEDIUM] %-12s requirement without any test reference: %s\n' traceability "$i"; done
  echo "$orph" | sed '/^$/d' | head -20 | while IFS= read -r i; do printf '[MEDIUM] %-12s test references an ID that no requirement defines: %s\n' traceability "$i"; done
  cov=$(( nd - $(echo "$unc" | grep -c . || true) )); echo "[INFO] traceability  covered requirements: $cov of $nd"
}

redact_secrets() { sed -E 's/(\bEAA[0-9A-Za-z]{4})[0-9A-Za-z]+/\1[redacted]/g; s/(sk-(proj|svcacct|admin)-[0-9A-Za-z]{4})[0-9A-Za-z_-]+/\1[redacted]/g; s/(sk-ant-[0-9A-Za-z]{4})[0-9A-Za-z_-]+/\1[redacted]/g; s/(sk-[0-9A-Za-z]{4})[0-9A-Za-z]{30,}/\1[redacted]/g; s/(AIza[0-9A-Za-z_-]{4})[0-9A-Za-z_-]{25,}/\1[redacted]/g; s/(APP_USR-[0-9A-Za-z]{4})[0-9A-Za-z-]+/\1[redacted]/g'; }

check_meta() {
  echo "== meta: Meta platform, WhatsApp and Embedded Signup smells (heuristic)"
  local use='graph\.facebook\.com|graph\.instagram\.com|connect\.facebook\.net|FB\.(init|login)|whatsapp_business|hub\.verify_token|hub\.challenge|X-Hub-Signature|fbq\(|WA_EMBEDDED_SIGNUP|facebook-android-sdk|react-native-fbsdk'
  files=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e "$use" "$TARGET" 2>/dev/null | head -40)
  tokens=$(grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" --exclude=.env.example --exclude=*.example -e '\bEAA[0-9A-Za-z]{30,}\b' "$TARGET" 2>/dev/null | head -5)
  [ -z "$files$tokens" ] && { echo "[INFO] meta         no Meta platform code detected"; return; }
  echo "$files" | sed '/^$/d' | head -15 | while IFS= read -r f; do printf '[INFO] %-12s Meta integration code: %s\n' meta "$f"; done
  [ -n "$tokens" ] && echo "$tokens" | while IFS= read -r l; do printf '[HIGH] %-12s Meta access token in code (rotate it): %s\n' meta "$(echo "$l" | sed -E 's/(\bEAA[0-9A-Za-z]{4})[0-9A-Za-z]+/\1[redacted]/' | cut -c1-120)"; done
  wh=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'hub\.verify_token|hub\.challenge' "$TARGET" 2>/dev/null | head -10)
  if [ -n "$wh" ]; then
    grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'x-hub-signature-256' "$TARGET" 2>/dev/null || report HIGH meta "a webhook handshake exists but no X-Hub-Signature-256 verification was found: anyone can forge events"
    grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'timingSafeEqual|hash_equals|compare_digest|ConstantTimeCompare|MessageDigest\.isEqual|secure_compare' "$TARGET" 2>/dev/null || report MEDIUM meta "no constant-time comparison found next to the webhook signature check"
    grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'dedup|idempot|processed_events|meta_events|event_id|ON CONFLICT|insertOrIgnore|firstOrCreate' "$TARGET" 2>/dev/null || report MEDIUM meta "webhook handler without visible deduplication (Meta retries for up to 7 days and sends duplicates)"
    echo "$wh" | while IFS= read -r f; do grep -niE "verify_?token[^=:]*[=:][[:space:]]*['\"][^'\"\$]{3,}['\"]" "$f" 2>/dev/null | head -2 | while IFS= read -r l; do printf '[HIGH] %-12s hard-coded verify token in %s: %s\n' meta "$f" "$(echo "$l" | cut -c1-120)"; done; done
  fi
  scan_pattern MEDIUM meta 'graph\.facebook\.com/(oauth|me|[0-9]+/|act_)' "${EXCL_BUILD[@]}" | redact_secrets | head -5
  ver=$(grep -rIhoE "graph\.facebook\.com/v[0-9]+\.[0-9]+" "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "$TARGET" 2>/dev/null | sort -u)
  [ -n "$ver" ] && echo "[INFO] meta         Graph API versions in code: $(echo $ver | sed 's#graph.facebook.com/##g'): pin one version in a single constant and check it against Meta's changelog"
  [ "$(echo "$ver" | grep -c .)" -gt 1 ] && report MEDIUM meta "more than one Graph API version in code: centralize the version"
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'GRAPH_(API_)?VERSION|graphVersion|graph_version|META_API_VERSION' "$TARGET" 2>/dev/null || [ -z "$ver" ] || report MEDIUM meta "Graph API version appears hard-coded in URLs, not in one configuration constant"
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e 'connect\.facebook\.net' "$TARGET" 2>/dev/null | head -3 | cut -c1-150 | while IFS= read -r l; do printf '[MEDIUM] %-12s Facebook SDK or pixel script (must load only after consent): %s\n' meta "$l"; done
  # Embedded Signup
  es=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'WA_EMBEDDED_SIGNUP' "$TARGET" 2>/dev/null)
  for f in $es; do
    grep -qE 'event\.origin|e\.origin|\.origin' "$f" 2>/dev/null || printf '[HIGH] %-12s WA_EMBEDDED_SIGNUP listener without an origin check: %s\n' meta "$f"
  done
  for f in $(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'FB\.login' "$TARGET" 2>/dev/null); do
    grep -qiE 'client_secret|app_secret|APP_SECRET|META_SECRET' "$f" 2>/dev/null && printf '[HIGH] %-12s app secret referenced in a file that runs FB.login (client code): %s\n' meta "$f"
  done
  [ -n "$es" ] && { grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'oauth/access_token' "$TARGET" 2>/dev/null || report MEDIUM meta "Embedded Signup found but no server-side code exchange (oauth/access_token) detected"
    grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'subscribed_apps' "$TARGET" 2>/dev/null || report MEDIUM meta "Embedded Signup found but no subscribed_apps call: webhooks will not arrive for onboarded WABAs"; }
  scan_pattern HIGH meta 'whatsapp-web\.js|@whiskeysockets/baileys|baileys|venom-bot|wppconnect|yowsup|whatsapp-api-js-unofficial' "${EXCL_BUILD[@]}" | redact_secrets | head -5
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e '(NEXT_PUBLIC|VITE|REACT_APP|EXPO_PUBLIC)_[A-Z_]*(META|FACEBOOK|FB|WHATSAPP|WABA)[A-Z_]*(SECRET|TOKEN)' "$TARGET" 2>/dev/null | head -3 | cut -c1-150 | while IFS= read -r l; do printf '[HIGH] %-12s Meta secret or token exposed through a public env prefix: %s\n' meta "$l"; done
}

check_ai() {
  echo "== ai: LLM provider and chatbot smells (heuristic)"
  local use='chat\.completions|responses\.create|generateContent|generate_content|messages\.create|api\.openai\.com|from ["'"'"']openai|import openai|OpenAI\(|generativelanguage\.googleapis\.com|@google/generative-ai|@google/genai|google-genai|google\.generativeai|vertexai|aiplatform\.googleapis\.com|api\.anthropic\.com|@anthropic-ai|import anthropic|anthropic\.Anthropic|bedrock-runtime|BedrockRuntime|AzureOpenAI|api\.cohere|api\.mistral'
  files=$(grep -rIlE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e "$use" "$TARGET" 2>/dev/null | head -40)
  [ -z "$files" ] && { echo "[INFO] ai           no LLM provider usage detected"; return; }
  echo "$files" | head -15 | while IFS= read -r f; do printf '[INFO] %-12s LLM provider code: %s\n' ai "$f"; done
  scan_pattern HIGH ai 'sk-(proj|svcacct|admin)-[0-9A-Za-z_-]{20,}|sk-[0-9A-Za-z]{40,}|AIza[0-9A-Za-z_-]{35}|sk-ant-[0-9A-Za-z_-]{20,}' --exclude=.env.example --exclude=*.example "${EXCL_BUILD[@]}" | redact_secrets | head -8
  scan_pattern HIGH ai 'dangerouslyAllowBrowser' "${EXCL_BUILD[@]}" | redact_secrets | head -5
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e '(NEXT_PUBLIC|VITE|REACT_APP|EXPO_PUBLIC|NUXT_PUBLIC)_[A-Z_]*(OPENAI|GEMINI|ANTHROPIC|GOOGLE_API|VERTEX|LLM|AI)[A-Z_]*(KEY|SECRET|TOKEN)' "$TARGET" 2>/dev/null | head -5 | cut -c1-150 | while IFS= read -r l; do printf '[HIGH] %-12s provider key exposed through a public env prefix: %s\n' ai "$l"; done
  for f in $(echo "$files"); do
    if grep -qE "use client|'use client'|\"use client\"|document\.|window\.|localStorage" "$f" 2>/dev/null && grep -qE 'fetch\(|axios|api\.openai\.com|generativelanguage' "$f" 2>/dev/null; then printf '[HIGH] %-12s provider call in a file that looks like client code: %s\n' ai "$f"; fi
    if grep -qE 'tool_calls|function_call|\btools\b|functionDeclarations' "$f" 2>/dev/null && grep -qE '\beval\(|\bexec\(|execSync|child_process|subprocess|os\.system|shell_exec|Function\(' "$f" 2>/dev/null; then printf '[HIGH] %-12s tool calling in a file that also executes code or shell (model-controlled execution): %s\n' ai "$f"; fi
  done
  grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'max_tokens|max_output_tokens|maxOutputTokens|max_completion_tokens|maxTokens' "$TARGET" 2>/dev/null || report MEDIUM ai "no output token limit found in any model call (cost and abuse control)"
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e "model[\"']?[[:space:]]*[:=][[:space:]]*[\"'][a-z0-9._:-]*(-latest|:latest)[\"']" "$TARGET" 2>/dev/null | head -5 | cut -c1-150 | while IFS= read -r l; do printf '[MEDIUM] %-12s floating model alias (behavior can change without a deploy): %s\n' ai "$l"; done
  grep -rIhoE "model[\"']?[[:space:]]*[:=][[:space:]]*[\"'](gpt-[a-z0-9.-]+|o[0-9][a-z0-9.-]*|gemini-[a-z0-9.-]+|claude-[a-z0-9.-]+)[\"']" "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "$TARGET" 2>/dev/null | sort -u | head -8 | while IFS= read -r m; do printf '[INFO] %-12s model id in code: %s (pin it in one configuration place and track its deprecation date)\n' ai "$m"; done
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e "(system(_prompt|Prompt|_message)?|SYSTEM_PROMPT|role[\"']?[[:space:]]*:[[:space:]]*[\"']system[\"'])[^\n]*(\\\$\{[^}]*(req|user|input|message|body|query)[^}]*\}|\{\{[^}]*(user|input|message)[^}]*\}\}|\+[[:space:]]*(req|user|input|message|body)\b)" "$TARGET" 2>/dev/null | head -5 | cut -c1-170 | while IFS= read -r l; do printf '[MEDIUM] %-12s user input interpolated into a system prompt (prompt injection surface): %s\n' ai "$l"; done
  grep -rInE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" "${EXCL_FILES[@]}" -e "(console\.(log|info|debug)|logger\.[a-z]+|logging\.[a-z]+|Log::[a-z]+|print)\(.*(prompt|messages|completion|conversation)" "$TARGET" 2>/dev/null | head -5 | cut -c1-170 | while IFS= read -r l; do printf '[MEDIUM] %-12s prompt or conversation logged (may contain personal data): %s\n' ai "$l"; done
  if grep -rIqE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'generativelanguage\.googleapis\.com|GEMINI_API_KEY|GOOGLE_API_KEY|@google/generative-ai' "$TARGET" 2>/dev/null && ! grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'vertexai|aiplatform|VERTEX' "$TARGET" 2>/dev/null; then
    echo "[INFO] ai           Gemini API key path detected: confirm the key belongs to a billed project (free tier may use data to improve products) and consider Vertex AI for IAM, regions and retention controls"
  fi
  grep -rIqiE "${EXCL_DIRS[@]}" "${EXCL_BUILD[@]}" -e 'AI assistant|asistente (virtual|de IA)|chatting with an AI|hablando con (una )?IA|you are talking to an AI|AI-generated|generado por IA|ai_disclosure' "$TARGET" 2>/dev/null || echo "[INFO] ai           no AI disclosure text found (EU AI Act Article 50(1) applies from 2026-08-02 to chatbots)"
}

dispatch() {
case "$CHECK" in
  third-party) check_third_party ;;
  replay) check_replay ;;
  trackers) check_trackers ;;
  secrets) check_secrets ;;
  envleak) check_envleak ;;
  sourcemaps) check_sourcemaps ;;
  ratelimit) check_ratelimit ;;
  unsubscribe) check_unsubscribe ;;
  agegate) check_agegate ;;
  dmca) check_dmca ;;
  compose) check_compose ;;
  analytics) check_analytics ;;
  adsense) check_adsense ;;
  seo) check_seo ;;
  tests) check_tests ;;
  meta) check_meta ;;
  ai) check_ai ;;
  traceability) check_traceability ;;
  origin) check_origin ;;
  headers) check_headers ;;
  debugroutes) check_debugroutes ;;
  all) check_third_party; check_replay; check_trackers; check_secrets; check_envleak; check_sourcemaps; check_ratelimit; check_unsubscribe; check_agegate; check_dmca; check_compose; check_analytics; check_adsense; check_seo; check_tests; check_meta; check_ai ;;
  *) echo "unknown check: $CHECK"; echo "checks: third-party replay trackers secrets envleak sourcemaps ratelimit unsubscribe agegate dmca compose analytics adsense seo tests traceability meta ai headers debugroutes origin all"; return 2 ;;
esac
}
RESULT=$(dispatch); rc=$?
printf '%s\n' "$RESULT"
if [ "$rc" -eq 2 ]; then exit 2; fi
HIGH=$(printf '%s\n' "$RESULT" | grep -c '^\[HIGH\]')
TOTAL=$(printf '%s\n' "$RESULT" | grep -cE '^\[(HIGH|MEDIUM|LOW)\]')

echo
echo "scan summary: check=$CHECK findings=$TOTAL high=$HIGH (heuristic; triage every finding)"
[ "$STRICT" -eq 1 ] && [ "$HIGH" -gt 0 ] && exit 1
exit 0
