---
name: web-game-dev
description: Visual and runtime controls for Three.js / WebGL games in TypeScript - light contrast and image-based lighting, one owner for exposure and tone mapping, contact ambient occlusion per quality tier, PBR materials that vary, geometry finished in headless Blender, GLB compression, fixed-step simulation, instancing and GPU memory release, plus asset-free photorealistic scenes and single-HTML prototypes (procedural PBR textures, lofted creatures, shell fur, hordes, game feel). Read before adding or changing a renderer, lights, materials, shaders, post-processing, GLB assets, game loop or physics in a browser game, before building a self-contained WebGL2 demo, and when a scene looks flat, washed out or cheap.
metadata:
  kind: guardrail
  role: router
  pack: games
---

# Web Game Development Guardrail

## Purpose & Scope

A browser game can use physically based materials, an environment map, compressed assets and instancing, and still look flat. Real case: a finished Three.js game had all of that, but its fill light was so strong that sunlit ground was only 1.6 to 2.8 times brighter than shadow in ten of its eleven biomes, no runtime ambient occlusion tied objects to the ground, and 19 of its 28 surface layers had constant roughness. Nothing was missing from the feature list. The numbers were wrong and nobody measured them.

This skill sets those numbers, says who owns each one, and shows how to measure them. Reference code that was compiled and run is in [snippets.md](snippets.md). Asset finishing is in `scripts/blender_polish.py`, shared byte for byte with `desktop-game-dev`.

It does not decide art direction. A stylized look may break a visual rule on purpose: record the exception and its reason in the project's decisions file.

For mechanics design and juice passes, read `reframe-game` first (when installed): it turns vague feedback into named techniques with starting numbers.
A new game starts from the genre presets in its lexicon (`#presets`). GAM-01.15 and GAM-01.27 still decide how they run here.

Read these only when the task needs them:

| Task | Read |
|---|---|
| A module of a built project: composer, light probe, fixed clock, Rapier, disposal | [snippets.md](snippets.md) |
| Scenes with no external assets, procedural creatures, fur, crowds, game feel, or one self-contained `.html` | [references/threejs-photoreal-single-html.md](references/threejs-photoreal-single-html.md) |
| A new single-HTML prototype | copy [references/photoreal-starter.html](references/photoreal-starter.html), then read only the parts you change |

## Applies When

Three.js or WebGL games, interactive 3D scenes and single-HTML demos of any genre: renderer setup, lights, environment maps, materials, `onBeforeCompile` patches, post-processing, GLB generation or import, quality tiers, the game loop, Rapier physics, world loading and unloading. Bevy and other native engines use `desktop-game-dev`.

## Controls

| ID | Rule | Sev |
|---|---|---|
| GAM-01.1 | The environment map is the only fill light. A scene with `scene.environment` has no `HemisphereLight` or `AmbientLight`. By day, a horizontal grey card in the sun is at least 3 times brighter than in shadow, measured with the probe in `snippets.md` for every biome and time of day | H |
| GAM-01.2 | The environment has something to reflect: an HDRI, or a procedural sky with a horizon, bright panels and a ground colour. A smooth gradient leaves metal and lacquer looking like plastic | M |
| GAM-01.3 | Exposure has one owner. `toneMappingExposure` already feeds the tone mapping effect of `postprocessing`, so no other uniform, grading shader or light scale multiplies by it again | H |
| GAM-01.4 | Tone mapping happens exactly once, after every HDR effect: AgX by default, in a `HalfFloatType` composer. With `postprocessing`: `renderer.toneMapping = NoToneMapping` and one `ToneMappingEffect`. With Three's own composer: `renderer.toneMapping = AgXToneMapping` and one `OutputPass`. A project uses one of the two stacks, never both | H |
| GAM-01.5 | Colour grading happens once, after tone mapping, and has a test with known inputs: a neutral grey stays neutral, and a "contrast" control increases contrast without removing chroma | M |
| GAM-01.6 | Contact ambient occlusion exists on every tier that can pay for it: `n8ao` at half resolution, or `GTAOPass` with Three's own composer, on desktop. The low tier uses soft contact blobs instead. A mobile limit never removes it from desktop. Its frame cost is measured before it is enabled | H |
| GAM-01.7 | Baked occlusion goes to `aoMap` (the glTF `occlusionTexture`), which darkens indirect light only. It is never multiplied into vertex colour or base colour, where it also dirties sunlit surfaces | H |
| GAM-01.8 | Large surfaces vary. A roughness map spans at least 0.1 and an albedo map drifts in hue, not only in brightness. A greyscale atlas tinted per piece does not meet this. The asset check fails on a constant map | H |
| GAM-01.9 | Materials contrast with each other: metal is metal (`metalness` 1), and lacquer, car paint, varnish and wet surfaces use `clearcoat`. A scene where every material is a mid-roughness dielectric fails review | M |
| GAM-01.10 | Every static mesh passes `apply_studio_finish` (angle bevel, weighted normals, applied transform, metres). A small piece gets a smaller bevel, never none. The exporter refuses an unfinished mesh | H |
| GAM-01.11 | There is one Blender kit. Generator scripts import `blender_polish.py`; they do not define their own scene reset, material or export helpers | M |
| GAM-01.12 | Delivered GLBs are compressed (`meshopt`, textures as WebP or KTX2) from an uncompressed original that is kept. Normals use at least 10 bits. Atlases with high GPU memory cost use KTX2, because WebP is decompressed in GPU memory | M |
| GAM-01.13 | The shadow box follows the player in whole texels, with recorded `bias` and `normalBias`. Beyond its range, distance is covered by cascades or a baked shadow, not left bright | M |
| GAM-01.14 | At most one rim or Fresnel light affects a surface, and it has a named owner. Shader rims, material patches and a back light do not stack | M |
| GAM-01.15 | One fixed clock advances all gameplay: physics, enemies, projectiles and vehicles. Rendering interpolates between the last two steps. No rule uses the frame delta | H |
| GAM-01.16 | A repeated static piece is drawn with `InstancedMesh` or `BatchedMesh`, with bounds computed after placement | M |
| GAM-01.17 | Every world has an owner that releases it: geometry, materials, each material's textures, render targets and Rapier worlds. A test loads and unloads the same world several times and `renderer.info.memory` returns to its starting values | H |
| GAM-01.18 | `three` stays inside the peer range of `postprocessing` and `n8ao`, and is installed once. Raising it is its own change, with screenshots before and after | M |
| GAM-01.19 | Each visual feature has a frame budget. The report gives median and 95th percentile frame time per tier, before and after, on named hardware and resolution | H |
| GAM-01.20 | Bloom reads HDR values with a threshold of 1 or more, so only emissive surfaces and highlights glow | M |
| GAM-01.21 | Visible props, furniture and architecture made in code have rounded or bevelled edges: `RoundedBoxGeometry`, `LatheGeometry`, or `ExtrudeGeometry` with `bevelEnabled`. `BoxGeometry` is accepted only for colliders and for pieces too far away to show an edge | H |
| GAM-01.22 | Characters and creatures are continuous skins (lofted profiles or tubes of variable radius along a curve) with smooth normals and joints that bend without gaps. They are never cylinders and spheres stuck together | H |
| GAM-01.23 | Main surfaces have no flat colour. A procedural material is a set of albedo, roughness and normal maps derived from one height field, and the scene holds real contrast: cloth and rugs at 0.85 to 0.95 roughness beside clearcoat marble, ceramic or eyes and brushed metal | H |
| GAM-01.24 | Scenes with fur, crowds or heavy post-processing have a quality selector the user can reach, with at least `HIGH` and `ULTRA`. It controls shader layers, shadow resolution, texture size and post-processing. Shell fur uses 5 to 7 layers and one draw call per coat | M |
| GAM-01.25 | Crowds use `InstancedMesh` with vertex-shader animation and a phase per instance, and neighbours are found with a spatial hash. Hundreds of rigid bodies, meshes or skeletons for a crowd are not accepted | H |
| GAM-01.26 | Motion is alive: feet do not slide while planted, the spine and body lean into turns, and with no input the character breathes, looks around and moves its secondary parts | M |
| GAM-01.27 | Strong impacts combine a short hitstop, shake scaled to power, directional particles and sound. The camera follows with a spring, leads slightly and never enters walls. `prefers-reduced-motion` turns shake and hitstop off | M |
| GAM-01.28 | A single-HTML prototype keeps separate logical modules, pins exact CDN versions, starts audio after a gesture with a visible mute control, shows frame rate, draw calls and instances, and warns when opened from `file://`. Before it is published, the CDN is replaced by local files (`third-party-privacy`) | M |
| GAM-01.29 | A prototype over about 1,500 lines, or whose first version loses detail, is built in two passes: engine, light, room and playable loop first; then only the hero, its shaders and its textures. No pass ends with stubs or placeholders | M |

Skill index:

| Skill | Owns |
|---|---|
| `desktop-game-dev` | the same visual targets in Rust and Bevy |
| `performance-benchmarking` | reproducible frame-time measurements and budgets |
| `test-integrity`, `test-evidence` | tests for the clock, disposal and asset checks |
| `third-party-privacy` | CDN use before publication, when installed |
| `ip-dmca` | licences of HDRIs, models, textures, fonts and sounds |
| `design-baseline`, `accessibility-review` | menus, HUD, reduced motion and input alternatives |
| `machine-budget` | long Blender batches and builds |

## Detection

- `grep -rnE 'HemisphereLight|AmbientLight|environmentIntensity' <source>` and, for each scene, run `measureKeyFill`.
- `grep -rnE 'toneMapping|toneMappingExposure|[eE]xposure' <source>`: count the writers and the places that multiply.
- `grep -rnE 'onBeforeCompile|[fF]resnel|[rR]im' <source>`: list every rim term and every global shader patch.
- `grep -rnE 'N8AO|SSAO|GTAO' <source>`: check which tiers enable it and why others do not.
- `grep -rnE '\.dispose\(|disposeUnused|clearCache' <source>`: a release function with no caller is a leak that looks solved.
- `grep -rnE 'getDelta|deltaTime|\bdt\b' <source>`: gameplay updates that receive the frame delta.
- `grep -rlE 'import bpy' <pipeline> | xargs grep -nE 'def (clear_scene|reset_scene|export_)'`: more than one definition means several kits.
- `npx gltf-transform inspect <file.glb>`: extensions, texture sizes, `COLOR_0` attributes, quantization.
- `npm ls three`: exactly one version.
- `grep -rnE 'new (THREE\.)?(BoxGeometry|CylinderGeometry)\(' <source>`: visible pieces with hard edges, and characters built from primitives.
- `grep -rnE 'PCFSoftShadowMap|OutputPass|ToneMappingEffect|cdn\.' <source>`: removed shadow type, mixed stacks, CDN addresses.

## Fix Recipes

Fix in this order. Each step changes how the next one looks, so take a screenshot from the same camera after each.

1. **Light ratio.** Remove hemisphere and ambient lights, then lower `scene.environmentIntensity` until the probe reads 3 or more. Set exposure afterwards.
2. **Exposure and tone mapping.** Keep one exposure and one curve. AgX compresses saturated colours more gently than ACES: review the palette after the switch instead of compensating in materials.
3. **Contact.** Add `n8ao` per tier with a radius under one metre. Move baked occlusion out of vertex colour.
4. **Materials.** Add roughness and hue variation to the largest surfaces first, then clearcoat and true metals.
5. **Geometry.** Regenerate near-camera pieces through `blender_polish.py`.
6. **Simulation and memory.** Move remaining systems to the fixed clock, then connect and test disposal.

Asset route:

```bash
blender -b --factory-startup --python-exit-code 1 --python make_crate.py   # imports blender_polish
npx gltf-transform webp raw/crate.glb tmp/crate.glb --quality 90
npx gltf-transform meshopt tmp/crate.glb public/crate.glb --level medium --quantize-normal 10
```

The loader needs `setMeshoptDecoder(MeshoptDecoder)`. These compressed files are for the web only: Bevy cannot read them.

Scenes without Blender or external assets: start from `references/photoreal-starter.html` and follow the contracts in the photoreal reference. GAM-01.10 to GAM-01.12 apply only when the project ships GLB files.

## Verification

- [ ] `measureKeyFill` is 3 or more for every daytime biome; the numbers are in the report.
- [ ] One exposure writer, one tone mapping step, one rim owner.
- [ ] Same-camera screenshots before and after, on the low and high tiers. Objects touch the ground on every tier that has occlusion.
- [ ] `blender -b --factory-startup --python-exit-code 1 --python blender_polish.py -- --self-test` ends with `OK`.
- [ ] No delivered GLB has a constant roughness map, occlusion in `COLOR_0`, or normals under 10 bits.
- [ ] The clock test gives the same result at 30 and 144 frames per second.
- [ ] Five load and unload cycles leave `renderer.info.memory` unchanged.
- [ ] Median and 95th percentile frame time per tier, before and after, on named hardware.
- [ ] No WebGL or shader errors in the console.
- [ ] Procedural scenes and prototypes also pass the list in the photoreal reference.

## Anti-Patterns & Traps

- Raising the fill light because shadows look dark. That is what flattens the scene; raise exposure or the key light instead.
- An environment map plus a hemisphere light: the same sky counted twice.
- Applying exposure in the grading shader when the tone mapping effect already did. Dark biomes get darker and bright ones brighter than their settings say.
- A "contrast" shader that mixes towards grey before tone mapping. It removes colour and adds almost no contrast.
- Turning ambient occlusion off for everyone because one phone was slow.
- Skipping the bevel on small pieces or `bevel=0` "to save triangles" next to the camera. Hard edges catch no highlight and read as placeholder art.
- Writing the right helper (weighted normals, cache release) and never calling it. Search for callers, not definitions.
- `material.dispose()` alone: its textures stay in GPU memory.
- `import` of `RGBELoader` in current Three.js (renamed `HDRLoader` in r180), or `PCFSoftShadowMap` (removed: it falls back to `PCFShadowMap` with a warning).
- Hardware antialiasing with a composer and ambient occlusion: it has no effect. Use the SMAA pass.
- Moving only vehicles to a fixed clock while enemies still use the frame delta. The two drift apart on slow machines.

## Remediation Prompt

`prompts/remediation/52-web-game-dev.md`
