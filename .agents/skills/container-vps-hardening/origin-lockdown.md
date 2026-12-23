# Origin Lockdown: closing the direct-IP path around a CDN or WAF

Reference guide for `OPS-01.13` to `OPS-01.18`. Examples use Traefik v3 and Cloudflare; the concepts apply to any reverse proxy and any CDN that publishes its egress ranges.

## The problem

A CDN or WAF only protects traffic that goes through it. If the origin server answers anyone who connects to its IP address, an attacker who learns the IP (old DNS records, certificate transparency logs, mail headers, scans) can send requests straight to the origin with the right `Host` header and skip the edge firewall, rate limits and bot protection. Attackers cannot forge the source address of a TCP connection, but they do not need to: they simply do not go through the CDN.

## Why the proxy layer and not the host firewall

- Containers publish ports through the container engine's own firewall rules, which commonly bypass host firewall tools (a rule written in the host firewall may not filter published container ports). A per-router allowlist inside the proxy always applies.
- A per-router middleware affects only the projects that opt in. Hostnames that are not proxied by the CDN, other projects on the same host and certificate issuance keep working.
- Certificate issuance by HTTP challenge is handled by the proxy's internal ACME router, which router middlewares do not wrap, so an allowlist on application routers does not break renewals.

## Layers (choose by threat and effort)

| Tier | Mechanism | Closes | Does not close |
|---|---|---|---|
| 1 | Per-router IP allowlist with the CDN's published ranges | Direct-IP access by anyone outside the CDN | Another customer of the same CDN pointing their own zone at your origin (they egress from the same ranges) |
| 2a | Secret request header added by the CDN and required by the router | The other-customer path (they do not know the secret) | Secret leakage; needs rotation |
| 2b | Authenticated origin pulls with your own client certificate (per-hostname or zone-level custom certificate, not the CDN's shared one) | The other-customer path, cryptographically | Operational complexity; certificate rotation |
| 3 | Tunnel (the origin connects out to the CDN; ports 80 and 443 closed) | Everything inbound | Requires running the tunnel daemon; the tunnel becomes a dependency |

Tier 1 is the minimum. Add 2a when the site is a real attack target; add 2b or 3 for high-value services.

## Tier 1: allowlist

1. Static proxy configuration: enable the file provider with watching, so updated range files apply without a restart.

```yaml
providers:
  file:
    directory: /etc/traefik/dynamic
    watch: true
```

2. Generate the middleware file from the CDN's official lists, on a schedule:

```bash
# once, then daily (cron or a systemd timer); paths are those of an installed project, copy the script to the server if the proxy runs elsewhere
bash .agents/skills/container-vps-hardening/scripts/cdn-allowlist.sh --out /etc/traefik/dynamic/cdn-allowlist.yml --name cf-only
```

   The script validates every entry, refuses short or shrinking lists, writes atomically and only when the content changed. The generated file looks like:

```yaml
http:
  middlewares:
    cf-only:
      ipAllowList:
        sourceRange:
          - "198.51.100.0/24"     # example addresses; the real list comes from the CDN
```

   With no `ipStrategy`, `sourceRange` is matched against the connection's remote address, which is the CDN edge when the proxy is the first hop. Do not add `ipStrategy.depth` here.

3. Opt in per project (labels on the web router only):

```yaml
labels:
  - "traefik.http.routers.${APP_SLUG}.middlewares=cf-only@file"
```

   If the router already has middlewares, put the allowlist first: `cf-only@file,other@docker`.

4. Optional, at the shared proxy entrypoint: trust forwarded headers only from the CDN so the client address survives.

```yaml
entryPoints:
  websecure:
    forwardedHeaders:
      trustedIPs: [ "<same CDN ranges>" ]
```

## Tier 2a: secret header

1. In the CDN, add a request-header rule that sets `X-Origin-Verify: <random 32+ bytes>` on requests to the hostname (Cloudflare: Transform Rules, Modify Request Header).
2. In the router rule, require it:

```yaml
- "traefik.http.routers.${APP_SLUG}.rule=Host(`${APP_DOMAIN:?}`) && Header(`X-Origin-Verify`, `${ORIGIN_VERIFY:?}`)"
```

   Requests without the header get a 404 from the proxy. Keep the value in the environment file, not in git. The rule text is visible in the proxy dashboard and logs, so keep the dashboard protected. Rotate by adding the new value at the CDN first, then switching the router, then removing the old rule (or accept a short maintenance window).

## Tier 2b: authenticated origin pulls

Use a client certificate you control (uploaded to the CDN for the hostname) and verify it at the proxy with your own CA:

```yaml
tls:
  options:
    cdn-mtls:
      clientAuth:
        caFiles: [ "/etc/traefik/certs/origin-pull-ca.pem" ]
        clientAuthType: RequireAndVerifyClientCert
```

Select it per router with `traefik.http.routers.${APP_SLUG}.tls.options=cdn-mtls@file`. Do not rely on the CDN's shared certificate alone: any customer of the CDN can present it.

## Preconditions at the CDN

- Encryption mode must validate the origin certificate end to end (for Cloudflare, "Full (strict)"). Flexible modes send plain HTTP to the origin and defeat the purpose.
- Every hostname that should be locked must be proxied (orange cloud). A DNS-only hostname will be blocked once the allowlist is on.

## Application impact: client IP and rate limits

- When the origin is locked, the CDN's client-address header (Cloudflare: `CF-Connecting-IP`) is trustworthy; when direct access is possible, anyone can forge it and bypass IP-based rate limits (see `rate-limiting`, `SEC-02.6`).
- Configure the application's trusted-proxy setting for the proxy network, and read the client address from the header chosen for the deployment. Test with a forged header from outside.

## Rollout and rollback

1. Generate the file and confirm the middleware loads (proxy dashboard or logs show no configuration errors).
2. Pick one low-risk project; add the opt-in label; deploy.
3. Verify (below). Then roll out project by project.
4. Rollback: remove the label from the router and redeploy. The break-glass case (the CDN is down and you need to serve visitors directly) requires turning DNS proxying off and removing the labels, so write that procedure in the runbook before you need it.

## Verification (run from a machine outside the CDN)

```bash
# direct to the origin with the real Host header: expect 403 (or 404 with tier 2a)
bash .agents/audit/scan.sh origin https://app.example.com <origin-ip>
# through the CDN: expect 200
curl -sI https://app.example.com | head -1
# certificate renewal still works: check the proxy logs after the next renewal window
```

Also request the origin by bare IP and by a wrong `Host`; both should yield 404 or a closed connection.

## Keeping it current

The CDN's ranges change rarely and new ranges are published before use. A daily job is enough. Alert when the job fails more than twice in a row; the last good list remains active meanwhile.

## Traps

- Applying the allowlist at the entrypoint for all routers: breaks non-proxied hostnames and other projects.
- Using `ipStrategy.depth` and matching the visitor instead of the CDN edge: the allowlist then compares the wrong address.
- Writing the CDN ranges by hand once and never updating them.
- Believing tier 1 stops a determined attacker: it stops scans and direct hits, not other customers of the same CDN.
- Monitoring probes that hit the origin by IP: point them at the public hostname through the CDN.
