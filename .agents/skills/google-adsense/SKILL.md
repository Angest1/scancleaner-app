---
name: google-adsense
description: Run AdSense on a website without policy suspensions or consent violations - ads.txt, Google-certified consent platform for EEA, UK and Switzerland, content and placement policy, no ads on non-content pages, invalid-traffic safeguards, child-directed settings, CSP and layout shift. Read before adding AdSense code, ad slots, auto ads or a consent banner for ads.
metadata:
  kind: guardrail
  pack: growth
---

# Google AdSense Guardrail

## Purpose & Scope

AdSense revenue depends on staying inside Google's program policies; a violation can disable ad serving or the whole account. Separately, serving personalized ads to visitors in the EEA, UK and Switzerland requires a Google-certified consent platform integrated with the IAB TCF (required since 2024-01-16 for the EEA and UK and 2024-07-31 for Switzerland; newly generated consent strings use TCF v2.3 since 2026-03-01). Traffic from a non-certified platform can receive only non-personalized or limited ads. AdSense is for websites; mobile apps use the mobile ads SDK (`android-hardening`).

## Applies When

AdSense code, auto ads, manual ad units, `ads.txt`, consent banners that affect ads, or a site that may start monetizing.

## Controls

| ID | Rule | Sev |
|---|---|---|
| ADS-01.1 | The account belongs to the legal owner of the site, uses 2-step verification and a monitored notification address, and has payment and tax details completed | M |
| ADS-01.2 | `ads.txt` is served at the domain root as plain text with status 200 (no cross-host redirect) containing the exact Google line from the account, and the site shows an authorized status in AdSense | H |
| ADS-01.3 | Visitors in the EEA, UK and Switzerland see a Google-certified TCF consent platform before personalized ad requests; without consent only non-personalized or limited ads are requested | C |
| ADS-01.4 | Consent is stored and honored consistently with the cookie banner; ad cookies and vendors are listed in the cookie policy and `docs/third-parties.md` | H |
| ADS-01.5 | Child-directed and under-age settings follow the age policy: no personalized ads for under-age or unknown-age users; the site is not child-directed unless configured as such with Google's settings | C |
| ADS-01.6 | Ads appear only on pages with original publisher content; never on errors, login, registration, checkout, thank-you, empty or redirect pages. Ads inside an authenticated application (for free-plan audiences) are an exception that needs a written decision and accepted-risk entry in the project's overlay skill: only screens with substantial publisher content, never beside primary actions, never for paying plans, never on settings, billing, auth or admin screens | H |
| ADS-01.7 | Placement follows policy: ads are clearly distinguishable, not placed where they mimic navigation or controls, and not close enough to buttons or links to cause accidental clicks, especially on mobile | H |
| ADS-01.8 | Invalid traffic safeguards: nobody clicks the site's own ads, no incentives to click or view, no traffic purchase or exchange, test and staging environments use test mode or no ad code | C |
| ADS-01.9 | Content respects publisher policies: no prohibited or restricted content, moderated user-generated content (`ip-dmca`), no scraped or auto-generated filler pages | H |
| ADS-01.10 | `robots.txt` does not block the AdSense crawler (`Mediapartners-Google`) from pages with ads; pages behind a login do not carry ads unless the crawler access feature is deliberately configured | M |
| ADS-01.11 | The privacy policy discloses Google and its partners' use of cookies for ads and explains how visitors can opt out or manage ad settings | H |
| ADS-01.12 | Ad slots reserve their space (explicit size or minimum height), load lazily below the fold and do not push content when they fill (`performance-review`, `seo-search-console`) | M |
| ADS-01.13 | If a Content Security Policy is used, ad documents follow Google's strict CSP guidance: a nonce on every script tag (including the ad code), `'strict-dynamic'`, and no host allowlists, because Google does not publish a stable domain list; the policy is tested in report-only mode first and the relaxed policy is limited to documents that carry ads | M |
| ADS-01.14 | Policy center messages, email alerts and site status are reviewed at least weekly, with a named owner and a response plan for warnings | M |
| ADS-01.15 | Ad eligibility is decided on the server from the account's entitlement (plan, subscription state, role) and returned to the client; the client never infers it, and ambiguous states (pending, paused, past due, profile not loaded) show no ads | H |
| ADS-01.16 | One list of sensitive routes (admin, billing, auth, settings, share links, driver or customer screens, legal pages) is defined; the ad library is purged (a page reload) when audience, consent or route stops allowing ads, because a loaded script cannot be unloaded | H |
| ADS-01.17 | Ads are enabled by one explicit switch that is off by default and honored only in production on indexable deployments; publisher and slot ids are public values; design-preview placeholders are disabled in production | M |
| ADS-01.18 | Site verification uses the account meta tag or `ads.txt`, served from the same configuration, instead of a script snippet in every document; the tag loads no script | M |
| ADS-01.19 | Documents with a per-response nonce are served `no-store` without validators (no ETag or 304 reuse), and every executable script in them receives that nonce | M |
| ADS-01.20 | Placements are explicit (auto ads off) and listed in one registry with routes and slot ids; adding a placement updates the registry, route rules, tests and the policy review | M |
| ADS-01.21 | The residual risk of a third-party script running in the page's origin is documented as accepted with its mitigations (httpOnly tokens, ads only for confirmed audiences, strict CSP only on ad documents, re-authentication for sensitive actions) | M |

## Detection

- `bash .agents/audit/scan.sh adsense` finds ad code, `ads.txt`, consent platform signals, robots rules and ad code on non-content pages; with a URL it checks the live `ads.txt`.
- Clean browser profile from an EEA vantage (or a test region setting): consent message appears before ad requests.
- Review every template that renders an ad slot against the non-content page list.
- AdSense site status, ads.txt status and policy center in the account.

## Fix Recipes

- `ads.txt` (replace the publisher id with the account's own):

```text
google.com, pub-0000000000000000, DIRECT, f08c47fec0942fa0
```

- Consent: use Google's own consent messaging in AdSense or a certified third-party platform from Google's current list; integrate it with the site's single cookie banner so there is one decision, stored once. Load the ad script after the consent platform initializes.
- Test mode in development and staging: render ad units with the test attribute from Google's documentation or omit ad code; never load production ad units there.
- Slot CSS: wrap each unit in a container with a fixed `min-height` for the expected sizes; lazy-load with an intersection observer.
- Robots: allow the AdSense crawler explicitly if the file is restrictive:

```text
User-agent: Mediapartners-Google
Allow: /
```

- Age policy: set child-directed and under-age treatment through the AdSense settings and tag parameters Google documents, driven by the `age-gate` outcome.
- Non-content pages: put the ad component only in article or content layouts, not in the base layout.
- CSP on ad documents only, following Google's strict policy guidance (nonce per response on every script tag, `'strict-dynamic'`); start with `Content-Security-Policy-Report-Only`, fix violations, then enforce; serve those responses `no-store` without ETag. Example shape:

```text
Content-Security-Policy: script-src 'nonce-{random}' 'strict-dynamic' 'unsafe-inline' https:; object-src 'none'; base-uri 'none'
```

  (`'unsafe-inline'` and `https:` are ignored by browsers that support nonces and `'strict-dynamic'`; they are fallbacks.) Confirm the current supported policy on Google's AdSense CSP help page.
- Audience decision on the server: return an `adsExposure`-style flag (ads, adsFree, unresolved) from the entitlement service and render slots only for `ads`; reload the document when the audience, consent or route stops allowing ads.

## Verification

- `ads.txt` fetched with `curl -sI` returns 200 and `text/plain`; AdSense shows it as found.
- With consent rejected in an EEA-like session, no personalized ad request is made.
- Layout shift on pages with ads stays within the vitals budget in a lab run and later in field data.
- No ad markup in the 404, login, dashboard and checkout templates (scanner and manual review).

## Anti-Patterns & Traps

- A cookie banner that is not a Google-certified platform, assuming it is enough for EEA ads.
- Putting the ad component in the base layout "for coverage".
- Refreshing the page or clicking your own ads to test.
- Auto ads on a thin-content or mostly-application site.
- Blocking `Mediapartners-Google` and then wondering why ads are generic.
- A CSP built from a hand-made host allowlist: Google's ad domains change and the list silently goes stale.
- A nonce missing on one script tag, or a nonce reused across cached responses.
- Inferring the plan on the client to decide ads instead of asking the server.

## Remediation Prompt

`prompts/remediation/28-google-adsense.md`
