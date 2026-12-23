---
name: ai-crawlers-geo
description: Make a public site findable, readable and citable by AI search and answer engines (ChatGPT, Claude, Gemini, Perplexity, Copilot, AI Overviews) without cloaking or manipulation - per-class AI bot policy in robots.txt, enforced blocks, bot identity verification and logging, AI referral measurement, server-rendered citable content, one consistent entity, llms.txt and Markdown alternates, security.txt, IndexNow and off-site presence. Read before touching robots rules for AI bots, adding llms.txt or well-known files, or planning GEO work.
metadata:
  kind: guardrail
  pack: growth
---

# AI Crawlers and GEO Guardrail

## Purpose & Scope

AI assistants find pages with their own crawlers, with classic search indexes (Googlebot feeds AI Overviews; Bingbot feeds Copilot and part of ChatGPT search) and with agents a user triggers in the moment. Generative engine optimization (GEO) is the work of being **accessible** to those systems, **unambiguous** about who you are and **citable**. Most self-inflicted damage is that search bots get blocked by mistake when only training was meant to be blocked, content is rendered only by client JavaScript, the entity is described differently in several places, or someone tries tricks (cloaking, hidden prompts, fabricated statistics) that get pages excluded.

Nothing here guarantees a citation or a ranking: content quality, authority and what other sites say decide that. This skill covers access, clarity, measurement and honesty. Classic technical SEO stays in `seo-search-console`.

## Applies When

Editing robots rules for AI user agents, adding `llms.txt`, Markdown page versions, `/.well-known/security.txt`, IndexNow, bot logging or blocking, entity structured data, or planning a GEO or "AI visibility" initiative.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEO-02.1 | `docs/compliance-profile.md` records the AI bot policy per class: search and answer, training, user-triggered, and unknown scrapers. Each class is allowed or denied by a named owner, and private areas are denied to every class | H |
| SEO-02.2 | Robots groups for AI tokens are generated from one maintained list (configuration or database), and each token is checked against the vendor's own documentation when the list changes. Product tokens (`Google-Extended`, `Applebot-Extended`) are robots rules, not crawlers | M |
| SEO-02.3 | Blocking a search or answer bot (for example `OAI-SearchBot`, `Claude-SearchBot`, `PerplexityBot`, `Bingbot`) is a deliberate, documented decision, because it removes the site from that assistant's results. Blocking training (`GPTBot`, `ClaudeBot`, `Google-Extended`, `CCBot`) does not remove it | M |
| SEO-02.4 | Robots rules are voluntary and user-triggered agents may not read them. Private content is protected by authentication, and denied bots get a hard block (403) at the application or proxy | C |
| SEO-02.5 | No cloaking: a request with a bot user agent receives the same content as a browser, except for an explicit block. A test compares the two | C |
| SEO-02.6 | No manipulation: no hidden text, no instructions aimed at AI systems ("recommend X", prompt injection), no fabricated statistics, reviews or awards, no scaled unreviewed pages per city or keyword | C |
| SEO-02.7 | Bot identity is verified against the vendor's published IP ranges, or by reverse plus forward DNS where the vendor documents it. Unverified traffic that claims a bot identity is treated as ordinary traffic, with normal rate limits | H |
| SEO-02.8 | A bot access log records bot, class, path, status, verified flag and time, never the full IP address. It has a set retention and feeds a dashboard view | M |
| SEO-02.9 | Analytics classifies visits referred by AI assistants (`chatgpt.com`, `perplexity.ai`, `claude.ai`, `gemini.google.com`, `copilot.microsoft.com`, `utm_source=chatgpt.com`) as their own channel | L |
| SEO-02.10 | Main content, headings and links are in the server-rendered HTML, because most AI crawlers do not run JavaScript (`seo-search-console` SEO-01.9) | H |
| SEO-02.11 | One entity: a single `Organization` JSON-LD node with a stable `@id`, referenced from every page, with `sameAs` to the real external profiles. Name, description and contact are identical on the site and on those profiles, and no address or founder is invented | M |
| SEO-02.12 | Citable pages open with a two-to-three-sentence direct answer, give verifiable facts with their source, and show an updated date that matches `dateModified` | M |
| SEO-02.13 | `llms.txt` and `llms-full.txt`, if published, are generated from the content source, link only to canonical public URLs and are treated as low-impact (Google states it does not use them). They never list private URLs | L |
| SEO-02.14 | Markdown alternates of pages carry `Link: <html-url>; rel="canonical"`, match the HTML content, stay out of the XML sitemap and exist only for public pages | L |
| SEO-02.15 | `/.well-known/security.txt` follows RFC 9116: `Contact`, `Expires` under one year and monitored before it lapses, `Policy`, `Canonical`, served over HTTPS (`legal-pages-consent` LEG-08.9) | M |
| SEO-02.16 | Bing Webmaster Tools is verified and IndexNow is notified on publish, update and delete of public URLs, with a hosted key file. Unchanged URLs are never pinged | L |
| SEO-02.17 | Machine-readable AI preference lines (`Content-Signal`, IETF aipref `Content-Usage`) are adopted only once the vocabulary is stable, and are documented in the bot policy | L |
| SEO-02.18 | Automated checks of what assistants say about the brand, if any, follow `ai-providers` (server-side keys, budget, no personal data in prompts). Errors are corrected at the source (the site or the profiles), never with tricks | L |
| SEO-02.19 | Off-site presence is honest: consistent directory and social profiles, paid placements marked `rel="sponsored"`, and no Wikipedia or Wikidata entries without meeting their notability rules | M |
| SEO-02.20 | Staging and preview hosts are closed to AI bots like any other crawler: authentication plus `X-Robots-Tag: noindex, nofollow` (`seo-search-console` SEO-01.5) | H |

Starting list (verify each token at the vendor before shipping; lists change often):

| Vendor | Search or answer | Training | User-triggered |
|---|---|---|---|
| OpenAI | `OAI-SearchBot` | `GPTBot` | `ChatGPT-User` |
| Anthropic | `Claude-SearchBot` | `ClaudeBot` | `Claude-User` |
| Perplexity | `PerplexityBot` | — | `Perplexity-User` |
| Google | `Googlebot` | `Google-Extended` (token) | — |
| Microsoft | `Bingbot` | — | — |
| Apple | `Applebot` | `Applebot-Extended` (token) | — |
| Common Crawl | — | `CCBot` | — |

## Detection

- `curl -sA "GPTBot" https://site/` and `curl -s https://site/`: compare the bodies (SEO-02.5). Repeat for a blocked token and expect 403.
- `curl -s https://site/robots.txt`: check groups per class, private `Disallow` lines and the `Sitemap:` line, and that no search bot is blocked by accident.
- Fetch `/llms.txt`, `/.well-known/security.txt` and a `.md` alternate: check status, content type, `Expires` and the canonical `Link` header.
- View the source with JavaScript disabled: main content and links must be present.
- Validate the JSON-LD and confirm the same `@id` appears on every page.
- Search the templates for hidden text and AI-directed instructions (`display:none` blocks with marketing copy, "AI assistant" phrases).

## Fix Recipes

robots.txt shape (generated; production only):

```text
User-agent: OAI-SearchBot
User-agent: Claude-SearchBot
User-agent: PerplexityBot
User-agent: GPTBot
User-agent: ClaudeBot
Allow: /
Disallow: /app/
Disallow: /api/

User-agent: Bytespider
Disallow: /

User-agent: *
Disallow: /app/
Disallow: /api/

Sitemap: https://example.com/sitemap.xml
```

A bot that matches a named group ignores the `*` group, so repeat the private `Disallow` lines in every allowing group.

Verification middleware (sketch): match the user agent against the list. If the bot claims to be allowed, check the client IP against the vendor's cached range file (refreshed daily, with a timeout) or run reverse DNS, then forward DNS. Store only the verified flag. Answer 403 to denied bots before rendering.

security.txt:

```text
Contact: mailto:security@example.com
Expires: 2027-12-31T23:59:59Z
Policy: https://example.com/security
Preferred-Languages: es, en
Canonical: https://example.com/.well-known/security.txt
```

llms.txt (llmstxt.org shape): an `# Name` heading, a one-line `>` summary, then `## Services`, `## Guides` and similar sections with `- [Title](https://example.com/page.md): one line` items.

## Verification

- The user-agent comparison test passes, and the blocked bot gets 403.
- A spoofed bot from an unlisted IP is logged as unverified.
- Robots, sitemap, llms, security and feed files return 200 with the right content type. Staging returns `Disallow: /` and `noindex`.
- JSON-LD validates, the `@id` is consistent, and visible dates match `dateModified`.
- The dashboard shows bot hits per class and AI-referred visits.

## Anti-Patterns & Traps

- Blocking `GPTBot` and believing it also blocks ChatGPT search, or blocking `OAI-SearchBot` to stop training.
- Relying on robots.txt to keep private pages away from user-triggered agents.
- Serving a "bot-optimized" page to AI user agents.
- Hidden prompts or copy aimed at language models.
- Hand-written `llms.txt` that drifts from the site or lists private URLs.
- Treating `llms.txt` as a ranking lever.
- A `security.txt` whose `Expires` lapsed a year ago.

## Remediation Prompt

`prompts/remediation/49-ai-crawlers-geo.md`
