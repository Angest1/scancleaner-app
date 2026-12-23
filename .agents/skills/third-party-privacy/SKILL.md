---
name: third-party-privacy
description: Remove or gate every third-party request that leaks visitor IPs or data (Google Fonts, CDNs, embeds, tile servers, captchas, SDKs) and keep a third-party inventory. Read before adding any external script, font, embed, SDK or map provider.
metadata:
  kind: guardrail
  pack: legal
---

# Third-Party Privacy Guardrail

## Purpose & Scope

Every request from the visitor's browser or device to another host discloses the visitor's IP address. In January 2022 a Munich regional court (LG München I) awarded EUR 100 and an injunction against a site that loaded Google Fonts from Google servers, which triggered mass warning letters in Germany; other courts have not all followed it. The fix is cheap: self-host. Relevance is highest when EU visitors are plausible.

## Applies When

Any HTML, bundle, stylesheet, email template or mobile screen references a host outside the project's own domains.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-02.1 | Fonts are self-hosted (bundled files or a build-time font loader that serves from the own domain); no runtime request to Google Fonts, Typekit or icon-font kits | H |
| LEG-02.2 | No production JS or CSS from public CDNs (cdnjs, jsDelivr, unpkg, Tailwind CDN, Bootstrap CDN); bundle locally | M |
| LEG-02.3 | Embeds use click-to-load facades and privacy modes (YouTube nocookie, no social widgets, no Gravatar) until consent | M |
| LEG-02.4 | Captchas and bot checks that call third parties are disclosed and consent-aware, or replaced by a self-hosted proof-of-work | M |
| LEG-02.5 | Map tiles, glyphs, sprites and geocoding are proxied or self-hosted, or the provider is disclosed as a processor with a transfer basis | M |
| LEG-02.6 | `docs/third-parties.md` lists every external host contacted: purpose, data sent, region, legal basis, DPA link, consent gate | H |
| LEG-02.7 | A test loads key pages with an empty cache and fails when an unlisted external host is requested before consent | M |
| LEG-02.8 | Emails and PDFs do not hotlink third-party images or tracking pixels | L |
| LEG-02.9 | Mobile builds ship without analytics or ad SDK defaults enabled; manifests and Gradle are reviewed for auto-initializing SDKs | H |

## Detection

- `bash .agents/audit/scan.sh third-party` on source, then on the build output (`.next`, `dist`, `build`, `public`).
- Browser or headless run with a request log (Playwright `page.on('request')`) on the home page, sign-up, app shell and legal pages; collect distinct hosts.

## Fix Recipes

- Next.js: use `next/font` (downloads at build and serves from your origin) or `@fontsource/*` packages; remove `<link href="https://fonts.googleapis.com...">`.
- Laravel or plain HTML: download the WOFF2 files, add `@font-face` with `font-display: swap`, preload only the critical weight.
- Icons: import SVGs or an icon package into the bundle; no kit scripts.
- YouTube: render a thumbnail and load `https://www.youtube-nocookie.com/embed/ID` only after a click.
- Facebook SDK and Embedded Signup scripts load from Meta hosts: gate them on consent or load them only on the onboarding page (`meta-platform`, `whatsapp-embedded-signup`).
- Tiles: if a third-party tile host remains, list it in `docs/third-parties.md`, disclose it in the privacy policy and consider a caching proxy on your domain.

## Verification

- Scanner output shows zero HIGH findings on source and build output.
- The request-log test passes in CI.
- The privacy policy third-party list equals `docs/third-parties.md`.

## Anti-Patterns & Traps

- Self-hosting the font file but keeping the Google stylesheet link as a fallback.
- Fonts requested from CSS inside a dependency (check the built CSS, not only your source).
- Declaring a CDN "fine because it is fast".

## Remediation Prompt

`prompts/remediation/02-third-party-assets.md`
