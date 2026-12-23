---
name: video-prod
description: Produce videos as code, audio first and headless - ads, Reels/Shorts, SaaS demos, technical explainers, game trailers and A/B variants - from a versioned video.spec.json with deterministic QA. Read on /video-prod or before creating a composition, render pipeline or variant matrix.
---

# Video Prod

## Purpose & Scope

Every video is a Git-diffable spec, timed by its master audio and checked before the final render. No interactive GUI steps.

## When to Use

`/video-prod`, or any new video, composition, render pipeline or variant batch.

Skip it for small copy, colour, margin or timing tweaks and one-off `ffmpeg` conversions.

## Preconditions & Inputs

Goal, audience, one call to action, format, brand tokens, licensed music and consented voices.

## Discovery Phase

Check which backends are installed. In `references/video-craft-lexicon.md`, search `{#anchor}` and read only that section.

## Workflow & Method

1. **Brief.** Read `#presets` first, then only what is needed: `#hooks-retention`, `#pacing-editing`, `#motion-typography`, `#audio-mastering`, `#safe-zones-formats`, `#backends-pipeline`. Fill `video.spec.json` from `templates/video.spec.example.json`. Budget 2.3 to 2.6 words/s in Spanish: 70 to 78 words for 30 s.
2. **Audio first.** Create or ingest the voice, extract word times to `transcript.json`, then derive scene lengths and ducking from it. Never the reverse.
3. **Backend per shot.** 2D, subtitles, brand UI: Remotion or FFmpeg. Product demos: headless Playwright. 3D only if the script needs it: Blender `--background --python` or frame-driven Three.js.
4. **QA gate.** On a draft render run `node <skill>/scripts/video-qa.mjs --input draft.mp4 --format 9:16 --out-sheet sheet.png --json`. Read the JSON and that single image, not loose frames.
5. **Final render and variants.** Export the master, then ratios, hooks and CTAs from the same spec. Run QA on each file.

## Outputs & Artifacts

Before composition code: `Scene | Timecode | Backend | Technique | Safe zone/QA`, plus the `video.spec.json` plan.

## Safe Actions & Guardrails

- Keep renders and caches out of Git; keep spec, transcript and code in it.
- Show only real product behaviour and claims with evidence. Use demo data, never customer data.

## Validation & Verification

QA exits 0 without unexplained `WARN`. Text stays inside the safe zones on the sheet; listen to the mix once.

## Failure Handling & Rollback

QA exit 1: fix the spec or mix and render the draft again. Exit 3: FFmpeg is missing; report QA as not run, never as passed.

## Success Criteria

The same commit renders the same video, and a new variant only changes the spec.

## Anti-Patterns & Traps

Animating before the voice exists, logo intros, linear moves, captions under native UI, one final render without a draft.

## Lightweight Variant

One clip without variants: short spec, one backend, QA always.
