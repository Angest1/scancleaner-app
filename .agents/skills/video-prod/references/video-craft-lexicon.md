# Video Craft Lexicon

Read one section at a time: search for its `{#anchor}`. Values are starting points to record in `video.spec.json` and correct with QA and retention data. Platforms change their interface and loudness targets: check the current ones before a large campaign.

| Anchor | Read it for |
|---|---|
| `#hooks-retention` | script, opening, conversion |
| `#pacing-editing` | rhythm, cuts, words per second |
| `#motion-typography` | movement, subtitles, legibility |
| `#audio-mastering` | voice, music, loudness |
| `#safe-zones-formats` | ratios, margins, contact sheet |
| `#backends-pipeline` | spec, Remotion, Playwright, Blender, FFmpeg |
| `#presets` | starting sets by video type |

## Retention, script and conversion {#hooks-retention}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Pattern Interrupt (0–1.5s Visual/Audio Hook)** | the viewer scrolls past before the message | movement, contrast or an unexpected statement in the first `1.5 s`, readable without sound | a hook unrelated to the content: they stay 3 s and leave |
| **Value Proposition First (No Logo Intros)** | the opening talks about the brand, not the viewer | the benefit in one sentence before `3 s`; the logo at the end or as a small corner mark | listing features instead of the result |
| **Problem-Agitate-Solve (PAS)** | the script has no tension | for 30 s: problem `5 s`, consequence `7 s`, solution `13 s`, action `5 s` | exaggerating the problem until it is not believable |
| **Open Loops & Payoff** | attention drops in the middle | open a question before `5 s`, close it before `80%` of the video | promising something that never arrives |
| **Visual Proof over Claims** | claims sound like advertising | every claim has `1` real proof on screen: product, number with source, gameplay | staged results or invented figures: they are also a legal risk |
| **Single Clear CTA** | the viewer does not know what to do next | `1` action, `3-5 s` on screen, spoken and written with the same verb | adding "follow, comment and visit" at the end |
| **A/B Hook Matrix (First 3s Swapping)** | nobody knows which opening works | `3` hooks over the same body; change only the first `2-3 s` | changing hook, music and CTA at once: the result explains nothing |

## Rhythm and editing {#pacing-editing}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Audio-First Timeline Lock** | image and voice drift apart | scene limits come from `transcript.json`: `{ "words": [{ "text", "startSec", "endSec" }] }`; convert to frames once, with `Math.round(sec * fps)` | rounding each duration separately: errors add up, so round the absolute times |
| **Visual Reset Cadence (2–3s Cut / State Change)** | static shots lose attention | a cut, zoom or state change every `2-3 s` in short video, `5-8 s` in explainers | cutting in the middle of a sentence only to meet the cadence |
| **J-Cuts & L-Cuts (Audio Lead/Lag)** | every cut feels abrupt | audio enters `200-400 ms` before the image (J) or continues after it (L) | overlapping two voices |
| **Match Cut & Continuity Motion** | the eye gets lost at each cut | keep position and direction of the subject within `10%` of the frame across the cut | matching shape but not direction of movement |
| **Beat-Sync / Hit-Sync Editing** | the cut and the music ignore each other | strong cuts on the beat, tolerance `±1 frame`; at `120 BPM` a beat is `0.5 s` | cutting on every beat: reserve it for the strong ones |
| **Dead Air & Breath Trimming** | silences slow the start | trim pauses over `300 ms`, leave `80-120 ms` of air; no silence in the first `0.5 s` | removing every breath: the voice sounds artificial |
| **Speech Rate Budgeting (~2.3–2.6 wps ES / ~2.5–2.8 wps EN)** | the script does not fit | `words = seconds * wps`: 30 s is `70-78` words in Spanish; reserve time for the CTA | speeding up the voice instead of cutting text; numbers and acronyms take longer than one word |

## Motion design and legible typography {#motion-typography}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Critically Damped Springs & Easing Curves (No Linear Moves)** | movement feels mechanical | entries `300-500 ms` with ease-out, exits `200 ms`; spring with `damping = 2 * sqrt(stiffness * mass)` | bounce on text or data; linear is only for progress bars and constant rotation |
| **Kinetic Subtitles (2–4 Words/Chunk, Active Highlight)** | most people watch without sound | `2-4` words per block, active word highlighted, at least `64 px` high at 1080 wide, `1-2` lines | breaking units such as "30 %" or a name between blocks |
| **Progressive Visual Disclosure (One Concept per Beat)** | the screen says everything at once | `1` new concept per sentence; earlier ones drop to `40%` opacity | showing the full diagram and then explaining it |
| **High-Contrast Backing / Scrims** | text is lost over video | contrast `>= 4.5:1` against the worst frame; scrim `50-70%` black or a solid box | checking contrast on one frame only |
| **Guided Camera Zoom & Pan (Ken Burns / UI Spotlight)** | the relevant detail is tiny | zoom `1.0 to 1.5-2.0` in `400-700 ms`, hold `>= 1.5 s`; capture at `2x` so it stays sharp | enlarging a 1x capture, or zooming in and out on every click |
| **Brand Token Parity (Shared CSS/Tailwind Palette & Fonts)** | the video does not look like the product | import the same tokens as the app; `0` loose hex values in scenes; wait for fonts before rendering | a font missing on the render machine falls back silently |

## Audio, voice and mix {#audio-mastering}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Integrated Loudness Normalization (typically -14 LUFS social / -16 LUFS web)** | the video sounds lower or louder than the rest | `targetLufs = -14` for social, `-16` for web, tolerance `±1 LU`; `loudnorm` in `2` passes | one pass changes gain over time and pumps the music |
| **True Peak Ceiling (<= -1.0 dBTP)** | distortion after the platform compresses | limiter at `-1.0 dBTP`, or `-1.5` before low bitrates | measuring sample peak: the real one between samples is higher |
| **Sidechain Audio Ducking (-12 to -18 dB bed under voice)** | music covers the voice | bed `12-18 dB` below the voice; attack `20-50 ms`, release `250-400 ms` | a short release makes the music breathe between words |
| **SFX Punctuation & Risers (Subtle, Non-Fatiguing)** | important moments have no weight | `1` effect per key event, `6-10 dB` below the voice; riser of `0.5-1.5 s` before a reveal | an effect on every transition tires quickly |
| **EQ Voice Clarity & High-Pass Rumble Filter (~80–100 Hz)** | the voice sounds dull or has rumble | high-pass at `80-100 Hz`, cut `2-3 dB` near `300 Hz`, lift `2 dB` at `3-5 kHz` | raising treble without a de-esser: "s" sounds hurt |
| **Zero-Clipping & Fade Guards (15–30 ms micro-fades on cuts)** | clicks at each audio cut | `15-30 ms` fade on both sides; `0` clipped samples | a fade so long that it eats the first consonant |

## Formats, ratios and safe zones {#safe-zones-formats}

`video-qa.mjs` draws these areas in red on the contact sheet.

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Vertical 9:16 Safe Zones (TikTok / Reels / Shorts)** | native buttons and description cover the text | `1080x1920`; keep free the top `14%`, the bottom `20-25%` (QA uses `25%`) and the right `15%` | centring in the frame instead of in the free area; each app and ad format differs |
| **Horizontal 16:9 Broadcast / YouTube Safe Margins (title-safe 90%)** | text touches the edge or the player bar | `1920x1080`; text inside the central `90%`: `5%` margin per side | captions at the bottom collide with the player controls and closed captions |
| **Square 1:1 / 4:5 Feed Framing** | vertical or horizontal pieces are cropped in the feed | `1080x1080` or `1080x1350`, `5%` margin, subject in the central square | cropping the 9:16 master automatically cuts titles |
| **Multi-Aspect Responsive Layouts (Single Spec -> N Ratios)** | each ratio is edited by hand | position by percentages of the safe area; `1` spec, `N` ratios, layout by `aspectRatio` | scaling the horizontal version into a vertical one with black bands |
| **Contact Sheet QA Grid (Start / Mid / End Keyframes per Scene)** | reviewing a video uses dozens of frames | `1` image with `9-12` frames, including the first and the last; add one per scene when there are more | the sheet does not show rhythm, sync or flicker: play the draft once |

## Video-as-code and headless backends {#backends-pipeline}

| Technique | Solves | Starting rule | Trap |
|---|---|---|---|
| **Declarative Video Spec (Git-Diffable JSON/TS)** | nobody can review or repeat an edit | `1` `video.spec.json` with scenes, times, assets and variants; validate it before rendering | values repeated in the components: the spec stops being the source |
| **Remotion / React-TSX Composition** | 2D motion, subtitles and brand UI | everything derives from `useCurrentFrame()`; `fps = 30`, or `60` for UI and gameplay | CSS transitions, `Date.now()` and `Math.random()` flicker between render workers; check its licence for companies |
| **Playwright Headless UI Capture (Deterministic 60fps Viewport)** | screen recordings show the browser and stutter | exact viewport, `deviceScaleFactor = 2`, one screenshot per frame with a controlled clock (`page.clock`), assembled at `60 fps` | the built-in video recording runs in real time and with its own quality: use it only for drafts |
| **Headless Blender (--background --python, Alpha PNG/ProRes)** | 3D shots that depend on a GUI | `blender -b scene.blend -P render.py -- <args>`; transparent film, `RGBA` PNG sequence, fixed seed | rendering straight to video: one crash loses everything, with PNG it resumes |
| **FFmpeg Filtergraph Compositing & Batch Export** | assembling and exporting many files | H.264 `yuv420p`, `crf 18` master, `+faststart`, AAC `48 kHz`; one command per variant from the spec | building commands as text: pass arguments as an array; missing `yuv420p` fails on phones |
| **Asset Caching & Hash-Based Incremental Rendering** | a text change renders everything again | cache key `sha256(scene + assets + code + versions)`; render only what changed | forgetting fonts or the backend version in the key: old scenes return |

## Presets by video type {#presets}

Start from the closest preset and drop what the message does not need. Every technique in bold is defined in the sections above under the same name.

### Preset A — `SaaS / Producto B2B (Demo + Conversión)`

Product demo with conversion, 45 to 90 s, 16:9 with a 9:16 cut.

#### Core Craft

- **Value Proposition First (No Logo Intros)**: the result for the customer before `3 s`.
- **Audio-First Timeline Lock**: scenes cut by sentence from `transcript.json`.
- **Playwright Headless UI Capture (Deterministic 60fps Viewport)** with **Guided Camera Zoom & Pan (Ken Burns / UI Spotlight)**: `2x` capture, zoom `1.5` on the active control.
- **Progressive Visual Disclosure (One Concept per Beat)**: `1` flow and up to `3` features.
- **Brand Token Parity (Shared CSS/Tailwind Palette & Fonts)**: the same tokens as the app.
- **Single Clear CTA**: end card of `4 s`.

#### Backend Stack

- **Playwright Headless UI Capture (Deterministic 60fps Viewport)**: clean captures with demo data.
- **Remotion / React-TSX Composition**: callouts, smooth cursor, subtitles and end card.

#### QA Rules

- **Horizontal 16:9 Broadcast / YouTube Safe Margins (title-safe 90%)**: `--format 16:9 --target-lufs -16`.
- **High-Contrast Backing / Scrims**: interface text readable on the sheet at its reduced size.

#### Anti-Patterns

- Recording the full screen with browser bars and unreadable text.
- Starting with 4 seconds of animated logo.
- Opening 5 tabs at once.

### Preset B — `Ad / Reel / Short de Marketing (9:16)`

Vertical ad, 15 to 30 s.

#### Core Craft

- **Pattern Interrupt (0–1.5s Visual/Audio Hook)**: understood without sound.
- **Visual Reset Cadence (2–3s Cut / State Change)**: `10-15` changes in 30 s.
- **Kinetic Subtitles (2–4 Words/Chunk, Active Highlight)** inside **Vertical 9:16 Safe Zones (TikTok / Reels / Shorts)**: centred in the free area.
- **A/B Hook Matrix (First 3s Swapping)**: `3` openings over the same body.
- **Sidechain Audio Ducking (-12 to -18 dB bed under voice)**: bed at `-15 dB`.
- **Single Clear CTA**: last `3-5 s`.

#### Backend Stack

- **Remotion / React-TSX Composition**: composition, subtitles and hooks as parameters.
- **FFmpeg Filtergraph Compositing & Batch Export**: batch of variants; B-roll, UI or one 3D shot only if it improves the hook.

#### QA Rules

- **Contact Sheet QA Grid (Start / Mid / End Keyframes per Scene)**: `--format 9:16 --target-lufs -14` on every variant, not only the master.
- **Speech Rate Budgeting (~2.3–2.6 wps ES / ~2.5–2.8 wps EN)**: at most `78` words in 30 s in Spanish.
- **Dead Air & Breath Trimming**: no pause over `0.5 s` at the start.

#### Anti-Patterns

- Subtitles covered by the description or the like and share buttons.
- Dead pauses of more than 0.5 s at the start.
- Exceeding the budget of words per second.

### Preset C — `Explainer Técnico / Educativo (16:9)`

Technical or educational explainer, 2 to 8 min.

#### Core Craft

- **Audio-First Timeline Lock**: each part of the diagram appears on its word, `±100 ms`.
- **Progressive Visual Disclosure (One Concept per Beat)**: diagrams built step by step, `1` element per sentence.
- **J-Cuts & L-Cuts (Audio Lead/Lag)**: `300 ms` between chapters.
- **Open Loops & Payoff**: the question before `10 s`, the answer in the last third.
- **Horizontal 16:9 Broadcast / YouTube Safe Margins (title-safe 90%)**: `5%` margin and free space for closed captions.
- **Integrated Loudness Normalization (typically -14 LUFS social / -16 LUFS web)**: between `-14` and `-16 LUFS`.

#### Backend Stack

- **Remotion / React-TSX Composition**: SVG diagrams and code with syntax highlighting.
- **Headless Blender (--background --python, Alpha PNG/ProRes)**: or frame-driven Three.js, only for spatial analogies.

#### QA Rules

- **Contact Sheet QA Grid (Start / Mid / End Keyframes per Scene)**: `--format 16:9`; one extra sheet per chapter in long videos.
- **Visual Reset Cadence (2–3s Cut / State Change)**: some change at least every `8 s`.

#### Anti-Patterns

- Static walls of text like slides.
- Talking about one component while another is on screen.
- 3D animation that distracts from the concept.

### Preset D — `Tráiler / Showcase de Videojuego`

Game trailer or showcase, 30 to 90 s.

#### Core Craft

- **Pattern Interrupt (0–1.5s Visual/Audio Hook)**: real gameplay before `2 s`.
- **Beat-Sync / Hit-Sync Editing**: strong cuts and hits on the beat, `±1 frame`.
- **SFX Punctuation & Risers (Subtle, Non-Fatiguing)**: a `1 s` riser before each reveal.
- **Visual Proof over Claims**: at least `80%` real gameplay, labelled when it is not.
- **High-Contrast Backing / Scrims**: title cards of `2-5` words for `1.5 s`.
- **Dead Air & Breath Trimming**: no waits or empty walks.
- **Single Clear CTA**: Wishlist or Play, with platforms, last `4-5 s`.

#### Backend Stack

- **FFmpeg Filtergraph Compositing & Batch Export**: assembly from clean gameplay captures, without debug HUD.
- **Remotion / React-TSX Composition**: title cards and end card.
- **Headless Blender (--background --python, Alpha PNG/ProRes)**: only for title or emblem shots.

#### QA Rules

- **Sidechain Audio Ducking (-12 to -18 dB bed under voice)**: combat audio and music separated in the mix; `-14 LUFS`.
- **True Peak Ceiling (<= -1.0 dBTP)**: explosions are where it is exceeded.
- **Contact Sheet QA Grid (Start / Mid / End Keyframes per Scene)**: the first frame already shows the game.

#### Anti-Patterns

- Starting with 10 seconds of credits or logos before showing gameplay.
- Strong cuts out of step with the musical beat.
- Combat audio saturated by music without ducking.
