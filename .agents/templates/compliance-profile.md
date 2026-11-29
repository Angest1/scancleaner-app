# Compliance Profile

> Copy to `docs/compliance-profile.md`. Owner: the person accountable for the product. Review on every release that adds accounts, payments, tracking, uploads, messaging, AI features or a new market. Unknown means applicable until proven otherwise.

- **Product**: `[name]` | **Domain**: `[example.com]` | **Last reviewed**: `[YYYY-MM-DD]` | **Reviewed by**: `[name]`
- **Legal entity**: `[razon social, tax id, country, registered address, contact email]`
- **Model**: `[B2C / B2B / both]` | **Stack**: `[e.g. Laravel + Postgres, Next.js + Valhalla, Android Kotlin]`

## Audience

- [ ] Minors plausible (games, education, family use): `[yes / no / unknown]`
- [ ] Minimum age policy: `[13 / 14 / 16 / 18]` (see `age-gate`)
- [ ] Employees or drivers of customers are tracked or scheduled by the product: `[yes / no]`

## Where users are

- [ ] Chile  - [ ] Other LatAm (`[countries]`)  - [ ] United States (`[states if known]`)  - [ ] EU / UK  - [ ] Other: `[ ]`

## Features (tick all that exist or are planned)

- [ ] Accounts and sign-up  - [ ] Social login  - [ ] Free tier without account
- [ ] Payments one-time  - [ ] Subscriptions or auto-renewal  - [ ] Free trials  - [ ] Coupons
- [ ] Marketing email  - [ ] SMS or WhatsApp marketing  - [ ] Push notifications
- [ ] Google Analytics or Tag Manager  - [ ] AdSense or other website ads  - [ ] Public pages meant to rank in search (Search Console)
- [ ] Analytics (other)  - [ ] Ads or ad SDKs  - [ ] Pixels  - [ ] Session replay (must be NO)  - [ ] Live chat widget
- [ ] User uploads or user-visible content  - [ ] Public profiles or shared links
- [ ] Third-party fonts, CDNs, embeds, captcha, map tiles  - [ ] Geocoding or routing providers
- [ ] Location or GPS tracking  - [ ] Open data or GTFS feeds  - [ ] Stock or licensed assets, 3D models
- [ ] AI or LLM features (providers: `[Gemini via Vertex / Gemini API / OpenAI / other]`)  - [ ] Chatbots (channels: `[web / WhatsApp / email / voice]`)
- [ ] Meta app (Facebook Login, Pixel, Conversions API)  - [ ] WhatsApp messaging  - [ ] WhatsApp Embedded Signup for customers (Tech Provider)
- [ ] Public API for third parties
- [ ] CDN or WAF proxies the site (`[Cloudflare / other]`): origin lockdown applies (`container-vps-hardening`)
- [ ] Mobile app: `[Android / iOS]`, distribution: `[APK sideload / Play / App Store]`

## Test policy (see `test-evidence`)

- Coverage thresholds (suite / changed lines): `[n / n]` percent | Mutation tool and break threshold for critical modules: `[tool, n]`
- CI result artifacts and retention: `[JUnit XML, coverage, n days]` | Release evidence signed by: `[role]`
- Strategy, flaky registry, waivers: `docs/testing/`

## Applicability decision

| Guardrail skill | Applies? | Reason or assumption | Status | Owner | Due |
|---|---|---|---|---|---|
| `age-gate` | `[yes/no]` | | `[pass/fail/n.a.]` | | |
| `third-party-privacy` | | | | | |
| `tracking-consent` | | | | | |
| `email-compliance` | | | | | |
| `billing-disclosure` | | | | | |
| `ip-dmca` | | | | | |
| `privacy-program` | | | | | |
| `legal-pages-consent` | | | | | |
| `google-analytics` | | | | | |
| `google-adsense` | | | | | |
| `seo-search-console` | | | | | |
| `secrets-hygiene` | yes | always | | | |
| `rate-limiting` | yes | always | | | |
| `input-hardening` | yes | always | | | |
| `auth-hardening` | | | | | |
| `web-hardening` | | | | | |
| `tenant-isolation` | | | | | |
| `endpoint-inventory` | yes | always | | | |
| `storage-uploads` | | | | | |
| `logging-audit` | yes | always | | | |
| `cache-realtime` | | | | | |
| `payments-security` | | | | | |
| `supply-chain-hygiene` | yes | always | | | |
| `test-integrity` | yes | always | | | |
| `test-evidence` | yes | always | | | |
| `meta-platform` | | | | | |
| `whatsapp-embedded-signup` | | | | | |
| `whatsapp-messaging` | | | | | |
| `ai-providers` | | | | | |
| `ai-chatbots` | | | | | |
| `container-vps-hardening` | | | | | |
| `monitoring-incident` | yes | always | | | |
| `android-hardening` | | | | | |

## Project skills (how this repository implements the base)

| Project skill | Extends | Coverage (met / partial / gap / accepted / n/a) | Last reconciled |
|---|---|---|---|
| `[ads]` | `[google-adsense]` | `[12 / 2 / 4 / 2 / 1]` | `[YYYY-MM-DD]` |

Run `bash .agents/audit/skill-sync.sh coverage` to fill this table.

## Human-only actions (code cannot do these)

- [ ] Counsel reviewed Terms, Privacy Policy and Cookie Policy on `[date]`
- [ ] DMCA designated agent registered on `[date]`, renew by `[date]` (only if user content is hosted)
- [ ] Vendor DPAs signed: `[list]`
- [ ] Trademark and domain checks: `[done / pending]`
- [ ] Exposed keys rotated at providers: `[list]`
- [ ] Insurance (cyber, tech E&O) considered: `[decision]`

## Assumptions and accepted risks

- `[assumption or accepted risk, owner, review date]`
