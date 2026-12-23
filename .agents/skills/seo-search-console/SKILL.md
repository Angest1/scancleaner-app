---
name: seo-search-console
description: Make a site technically eligible for Google Search and monitor it with Search Console - verified domain property, robots and sitemaps, canonical and status-code hygiene, rendering, metadata, structured data, Core Web Vitals, noindex for private areas and share links, staging protection and a weekly review routine. Read before launching, changing URLs, adding routes, or touching robots, redirects, meta tags or sitemaps.
metadata:
  kind: guardrail
  pack: growth
---

# SEO and Search Console Guardrail

## Purpose & Scope

Most ranking damage is self-inflicted: a `noindex` or `Disallow: /` shipped to production, a staging site indexed, canonical or redirect mistakes, client-rendered content Google cannot see, soft 404s, private share links appearing in results. This skill covers technical eligibility and the Search Console routine that proves it. It cannot guarantee positions: content quality, authority and competition decide ranking.

## Applies When

Launching or migrating a site, adding public pages or routes, changing URL structure, editing robots rules, sitemaps, redirects, meta tags or structured data, or preparing Search Console.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEO-01.1 | A Search Console domain property is verified with a DNS TXT record, with at least two owners from organization accounts | H |
| SEO-01.2 | `robots.txt` exists at the root, returns 200, declares the sitemap, does not block pages, styles, scripts or images needed for rendering, and is never `Disallow: /` in production | C |
| SEO-01.3 | `noindex` appears only where intended (application screens, results, thank-you pages, staging); a CI or post-deploy check proves production marketing pages are indexable | C |
| SEO-01.4 | Private areas are never indexable: application, admin, API, internal search and every URL that carries a secret (share links, invites, reset links) send `noindex, nofollow` (header or meta) and a strict referrer policy; they are not in the sitemap | C |
| SEO-01.5 | Staging, preview and development hosts are protected by authentication and also send `X-Robots-Tag: noindex, nofollow`; robots rules alone are not relied on | H |
| SEO-01.6 | The XML sitemap lists only canonical, indexable URLs that return 200, stays within 50,000 URLs and 50 MB per file (use an index beyond that), has accurate `lastmod`, and is submitted in Search Console | M |
| SEO-01.7 | Every indexable page has a self-referencing absolute canonical; one scheme and one host (www or apex) are enforced by a single 301; trailing-slash and parameter rules are consistent | H |
| SEO-01.8 | Missing pages return real 404 or 410 (no soft 404); permanent moves use one-hop 301s; no chains, loops or temporary redirects for permanent moves; server errors are monitored | H |
| SEO-01.9 | Critical content and internal links exist in the rendered HTML (server rendering, static generation or prerendering) and links are real `<a href>` elements; checked with the URL Inspection live test | H |
| SEO-01.10 | Each indexable page has a unique title and meta description, one `<h1>`, meaningful headings, descriptive anchors, image `alt` text and an accurate `lang` attribute | M |
| SEO-01.11 | Multi-language or multi-region sites use reciprocal `hreflang` with `x-default`; language versions are not auto-redirected by IP | M |
| SEO-01.12 | Structured data is valid JSON-LD that matches visible content and uses types that apply; no fabricated reviews, ratings or prices | M |
| SEO-01.13 | Core Web Vitals field data (75th percentile) meets Google's current "good" thresholds (LCP 2.5 s, INP 200 ms, CLS 0.1 at the time of writing; confirm on web.dev) and is reviewed in Search Console | M |
| SEO-01.14 | Mobile-first: same content, metadata and structured data on mobile as desktop, viewport meta tag, usable tap targets | M |
| SEO-01.15 | Programmatic or templated pages each have a unique purpose and substantive content; thin, duplicated or scaled low-value pages are not generated | H |
| SEO-01.16 | User-generated links use `rel="ugc nofollow"`, paid links use `rel="sponsored"`; spam and hacked-content signals are monitored | M |
| SEO-01.17 | Open Graph and social card tags exist per page with absolute image URLs | L |
| SEO-01.18 | The Indexing API is not used for ordinary pages; discovery relies on sitemaps and internal links | L |
| SEO-01.19 | A weekly Search Console review covers Page indexing, Performance, Core Web Vitals, Sitemaps, Security issues and Manual actions, with alerts to a monitored mailbox | M |
| SEO-01.20 | URL or domain migrations have a one-to-one 301 map, a kept sitemap for the old URLs during the transition and Search Console's change-of-address step for domain moves | M |

## Detection

- `bash .agents/audit/scan.sh seo` (static, in the repository) and `bash .agents/audit/scan.sh seo https://example.com` (live: robots, sitemap, home page signals, soft 404, redirects).
- Search Console: Page indexing report reasons, sitemap status, URL Inspection on key templates, Core Web Vitals, Security and Manual actions.
- Searching `site:example.com` for private paths and staging hosts.

## Fix Recipes

robots.txt baseline:

```text
User-agent: *
Disallow: /app/
Disallow: /admin/
Disallow: /api/
Sitemap: https://example.com/sitemap.xml
```

Careful with private-but-linked URLs: a `Disallow` stops crawling, so Google may never see a `noindex`, and the URL can stay indexed from links. For pages that must disappear from results use `noindex` and let them be crawled, or require authentication.

Private and staging protection at the reverse proxy (Traefik example): a headers middleware with `customResponseHeaders.X-Robots-Tag=noindex, nofollow` on the share-link, application and staging routers, plus a basic-auth or allowlist middleware on staging.

Framework notes (examples): in Next.js use the metadata API for titles, descriptions and `alternates.canonical`, and `app/sitemap.ts` and `app/robots.ts` generated from the environment; in Laravel use a sitemap package and an environment-aware robots route; a client-rendered SPA needs server rendering or prerendering for public pages.

Page indexing report triage:

| Reason | Usual cause and fix |
|---|---|
| Crawled, currently not indexed | Thin or duplicate content; improve uniqueness and internal links |
| Discovered, currently not indexed | Weak internal linking or crawl demand; link from indexed pages, fix speed |
| Duplicate without user-selected canonical | Missing or inconsistent canonicals; add self-referencing canonicals |
| Soft 404 | Page says "not found" with status 200 or has no content; return 404 or add content |
| Blocked by robots.txt | Rule too broad; remove or narrow |
| Excluded by noindex | Intended for private pages; a defect if on public ones |
| Page with redirect | Normal for redirected URLs; remove them from sitemaps |

Search Console setup: add the domain property, verify by DNS TXT, submit the sitemap, inspect key templates, review reports weekly, use the removals tool only for urgent temporary removals.

## Verification

- Live scan shows 200 for robots and sitemap, no `noindex` on public pages, a real 404 for a random path, single-hop redirects.
- URL Inspection live test shows the rendered HTML contains the main content and links.
- A private share link and a staging URL return `noindex` and are absent from `site:` results.
- Structured data passes the Rich Results Test; vitals reviewed in Search Console.

## Anti-Patterns & Traps

- Shipping the staging `robots.txt` or `noindex` meta to production.
- Using `Disallow` to deindex pages.
- Canonical pointing to a redirecting or noindex URL.
- Submitting sitemaps full of redirected or 404 URLs.
- Duplicating pages per city or keyword to "capture" searches.
- Treating the "request indexing" button as a ranking tool.

## Remediation Prompt

`prompts/remediation/29-seo-search-console.md`
