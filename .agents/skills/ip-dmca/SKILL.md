---
name: ip-dmca
description: Protect against copyright and licensing claims - DMCA designated agent and takedown workflow for user content, asset and font license inventory, map and open-data attribution, dependency licenses, trademark clearance. Read before accepting uploads, adding images, fonts, 3D models, map or GTFS data, or publishing a brand.
metadata:
  kind: guardrail
  pack: legal
---

# Intellectual Property and DMCA Guardrail

## Purpose & Scope

Two separate risks. First, hosting user content: the DMCA safe harbor (17 USC 512) protects a service only if it has a registered designated agent (USD 6 at the Copyright Office, renewed every three years, also displayed on the site), a takedown process and a repeat-infringer policy. Statutory damages per infringed work run from USD 750 to 30,000, up to USD 150,000 if willful. Second, your own assets: the safe harbor does not cover images, fonts or data you publish yourself, so every asset needs a license on record.

## Applies When

Users upload or publish content (images, logos, route notes, comments), or the product ships third-party images, fonts, icons, 3D models, music, map data, GTFS feeds or code.

## Controls

| ID | Rule | Sev |
|---|---|---|
| LEG-06.1 | If user content is hosted: DMCA designated agent registered at the Copyright Office, renewal date in a calendar, agent details published at `/legal/dmca` | H |
| LEG-06.2 | A takedown workflow exists: valid-notice checklist, expeditious removal, uploader notification, counter-notice, restoration rules, log of actions | H |
| LEG-06.3 | A repeat-infringer policy is in the terms and enforced by account actions | M |
| LEG-06.4 | A report-content mechanism exists for public UGC, plus notice-and-action for EU audiences | M |
| LEG-06.5 | `docs/licenses/assets.md` lists every image, font, icon, video, audio and 3D model with source, license, attribution duty and proof of purchase or terms link | H |
| LEG-06.6 | No scraped, search-engine or unlicensed images; reference images supplied for style only are not shipped | C |
| LEG-06.7 | Map and data attribution is visible in the UI where licenses require it (OpenStreetMap contributors, tile and geocoding providers, GTFS agency terms) and ad-supported or commercial use is confirmed per dataset | H |
| LEG-06.8 | Dependency licenses are checked against an allowlist; AGPL, GPL, SSPL and non-commercial licenses are flagged before use in a closed SaaS or app | M |
| LEG-06.9 | Brand name, logo and domain are checked against trademark registers of target markets before launch; third-party logos follow the owners' brand rules | L |

## Detection

- `bash .agents/audit/scan.sh dmca` detects upload or UGC features and the presence of a DMCA page.
- Package license listing: `pnpm licenses list`, `composer licenses`, `cargo deny check licenses`, Gradle license plugin.
- Asset sweep: list files under `public`, `assets`, `res`, `app/src/main/res`, then confirm each appears in the inventory.

## Fix Recipes

- Create `/legal/dmca` with agent name, postal address, email, phone, notice requirements and counter-notice steps; link it in the footer and terms.
- Add a `takedowns` table (case id, content id, claimant, received_at, action, resolved_at) and an admin action that disables content without deleting evidence.
- Add an attribution component for the map and credits screen listing providers and data licenses.
- Add a CI step that fails on disallowed licenses.

## Verification

- The agent appears in the public directory search and on the site page; the renewal date is on a calendar.
- Every shipped asset has an inventory row; spot check five at random.
- The map UI shows the required attribution at all zoom levels and in the mobile app.

## Anti-Patterns & Traps

- Registering an agent but not publishing the contact on the site.
- Treating the DMCA agent as protection for assets you copied yourself.
- Assuming "free" icons or fonts allow commercial redistribution without checking.
- Forgetting that GTFS feeds carry per-agency licenses.

## Remediation Prompt

`prompts/remediation/06-dmca-ip-licenses.md`
