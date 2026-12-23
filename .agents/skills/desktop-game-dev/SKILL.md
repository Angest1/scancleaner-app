---
name: desktop-game-dev
description: Foundation and controls for native desktop games in Rust and Bevy, Godot 4.8 and Unreal Engine 5.x - simulation that runs headless, fixed-step physics with Avian or Rapier, HDR camera with AgX, SSAO and TAA, image-based light as the only fill, GLB files Bevy can read, geometry finished in headless Blender, versioned disk cache for generated assets and build profiles. Read before creating a Bevy, Godot or Unreal game (.gd, .tscn, .tres, project.godot, .uproject), or changing its camera, lights, materials, physics, schedules, asset pipeline, cache or Cargo profiles, and when a scene looks flat or development builds run slowly.
metadata:
  kind: guardrail
  role: router
  pack: games
---

# Desktop Game Development Guardrail

## Purpose & Scope

A new Bevy project starts with choices that are expensive to change later: whether the rules can run without a window, which clock moves the world, how light is measured, and which GLB features the engine can read. This skill fixes those choices at the start.

The visual targets are the same as in `web-game-dev`, because they come from the same measured failures: fill light almost as strong as the sun, no contact occlusion, constant roughness, unbevelled pieces, exposure applied twice and two clocks in one simulation. What changes is the engine.

Code that was compiled and run is in [snippets.md](snippets.md), with a table of names for older versions. Asset finishing is in `scripts/blender_polish.py`, shared byte for byte with `web-game-dev`.

For mechanics design and juice passes, read `reframe-game` first (when installed): it turns vague feedback into named techniques with starting numbers.
A new game starts from the genre presets in its lexicon (`#presets`). The controls below still decide how they run in each engine.

The engine decides which controls and which reference apply. Read only the row in use:

| Engine | Controls | Detail and code | Evidence |
|---|---|---|---|
| Rust and Bevy | GAM-02 | [snippets.md](snippets.md) | compiled and run |
| Godot 4.8 | GAM-03 | [references/godot.md](references/godot.md), and [references/godot-characters.md](references/godot-characters.md) for fur, eyes, growth and idle motion | preventive baseline; code run in the engine |
| Unreal Engine 5.x | GAM-04 | [references/unreal.md](references/unreal.md) | preventive baseline from official documentation; not run |

A preventive baseline has no audited game behind it. When a real project contradicts a rule, record the measurement and correct the rule.

## Applies When

Rust games with Bevy: project creation, plugins and schedules, camera and post-processing, lights and environment maps, materials, GLB assets, Avian or Rapier physics, procedural generation, Cargo profiles. Packaging and signing belong to `desktop-release`. Browser games use `web-game-dev`.

Also Godot projects (`project.godot`, scenes, GDScript, shaders, import settings) and Unreal projects (`.uproject`, `Source/`, materials, levels, Python import tools).

## Controls

| ID | Rule | Sev |
|---|---|---|
| GAM-02.1 | Simulation and view are separate plugins. The simulation names no camera, light, mesh, material or window, and runs under `MinimalPlugins`. The view reads simulation state and never changes it | H |
| GAM-02.2 | All gameplay and physics run in `FixedUpdate` and `FixedPostUpdate` at one recorded rate. Bodies the player sees use `TransformInterpolation`. A headless test gives the same result at low and high frame rates | H |
| GAM-02.3 | The main camera has `Hdr`, `Tonemapping::AgX`, `Msaa::Off`, `ScreenSpaceAmbientOcclusion` and `TemporalAntiAliasing`. SSAO and TAA need `Msaa::Off`; with multisampling on, SSAO does not run and only logs an error | H |
| GAM-02.4 | The environment map is the only fill: `GlobalAmbientLight::NONE`, because Bevy adds an ambient term by default. By day, a horizontal grey card in the sun is at least 3 times brighter than in shadow | H |
| GAM-02.5 | Release scenes use a prefiltered `EnvironmentMapLight` (`.ktx2` diffuse and specular). `GeneratedEnvironmentMapLight` is accepted for procedural skies and prototypes. The map has a horizon and bright panels, not a smooth gradient | H |
| GAM-02.6 | Light uses physical units (lux for the sun, cd/m² for the environment) and `Exposure` on the camera is the only exposure control. Brightness is never fixed by multiplying lights or material colours | M |
| GAM-02.7 | Contact is covered at two scales: SSAO for corners and `ContactShadows` where objects meet the ground. Quality tiers lower their level before removing them, and the log is checked for "not loaded" warnings, because SSAO disables itself on weak GPUs | M |
| GAM-02.8 | Directional shadows use a `CascadeShadowConfig` with a recorded maximum distance suited to the scene. Bias values are changed only with a screenshot of the artefact they fix | M |
| GAM-02.9 | GLB files for Bevy contain no `EXT_meshopt_compression`, `KHR_mesh_quantization`, `KHR_draco_mesh_compression`, `EXT_texture_webp` or `KHR_texture_basisu`. A check in the asset step rejects them. Web builds of the same asset are a separate output | H |
| GAM-02.10 | Every static mesh passes `apply_studio_finish` (angle bevel, weighted normals, applied transform, metres), and generator scripts import `blender_polish.py` instead of copying helpers | H |
| GAM-02.11 | Large surfaces vary: roughness maps span at least 0.1 and albedo drifts in hue. Baked occlusion goes to `occlusion_texture`, never into vertex or base colour | H |
| GAM-02.12 | Metals are metallic, and lacquer, paint and varnish use `clearcoat`. Clearcoat textures need the `pbr_multi_layer_material_textures` feature; plain clearcoat factors do not | M |
| GAM-02.13 | Expensive generated assets are cached under `ProjectDirs::cache_dir()` with a RON manifest that stores generator version, parameters and seed. A mismatch, a missing file or damaged data regenerates the entry. Writes are atomic, a cache failure never stops the game, and the cache is never committed | H |
| GAM-02.14 | The `dev` profile optimizes dependencies (`opt-level = 3`) and lightly optimizes the game (`opt-level = 1`). `dynamic_linking` is a development-only feature and never reaches a release build | M |
| GAM-02.15 | Repeated pieces share the same mesh and material handles, so Bevy can batch them. No system calls `Assets::add` every frame | M |
| GAM-02.16 | Bevy and the physics crate are pinned as a pair that supports the same Bevy version. An upgrade is its own change: read the migration guide, compile, run the headless tests, compare screenshots | H |
| GAM-02.17 | Transparent objects and particles are checked in motion under TAA, and `TemporalAntiAliasing::reset` is set on camera cuts and teleports | M |
| GAM-02.18 | Each visual feature has a frame budget. The report gives median and 95th percentile frame time per tier, before and after, measured in a release build on named hardware | H |

Godot 4.8 (preventive baseline):

| ID | Rule | Sev |
|---|---|---|
| GAM-03.1 | Godot is pinned to one version and uses the Standard build. GDScript is strictly typed, enforced by `untyped_declaration=2`. .NET or GDExtension needs a recorded reason | H |
| GAM-03.2 | `physics/3d/physics_engine` is set to `Jolt Physics` by name. Gameplay runs in `_physics_process` with physics interpolation on, and a headless test gives the same state at 30 and 144 frames per second | H |
| GAM-03.3 | The renderer is chosen first and recorded. No scene depends on an effect its renderer ignores: contact shadows, multi-bounce occlusion, SSIL and SDFGI exist only in Forward+ | H |
| GAM-03.4 | One `WorldEnvironment` with an HDR `PanoramaSkyMaterial` is the only fill: ambient comes from the sky, never from a flat colour. The sky has a horizon and bright panels, and by day the grey card ratio is 3 or more | H |
| GAM-03.5 | Tone mapping is AgX and `tonemap_exposure` is the only exposure control. Glow has an HDR threshold above 1.0 and is added after the light ratio is right | H |
| GAM-03.6 | In Forward+, contact uses SSAO, screen-space contact shadows and multi-bounce occlusion. The last two are off by default. Interior lamps get no contact shadows, so they rely on shadow maps and baked occlusion | H |
| GAM-03.7 | Each scene has one source of diffuse indirect light: SDFGI for prototypes, baked `LightmapGI` with UV2 for static interiors, SDFGI or `VoxelGI` for levels generated at run time | M |
| GAM-03.8 | Lights have a real size (`light_size`, `light_angular_distance`), and the sun has a recorded shadow distance suited to the scene | M |
| GAM-03.9 | GLB files contain no meshopt, quantization or Draco compression, because Godot does not load them. Web builds of the same asset are a separate output | H |
| GAM-03.10 | The importer drops `KHR_materials_clearcoat` without a message. The project restores it with an import extension, and a test loads a varnished asset and checks it | H |
| GAM-03.11 | Static meshes pass `apply_studio_finish`. Materials contrast: roughness maps span at least 0.1, cloth and raw wood stay rough, varnish, ceramic and eyes use clearcoat, metals are metallic | H |
| GAM-03.12 | Photo scans are lit: unlit materials and photos in the emission channel are moved to albedo by an import script | M |
| GAM-03.13 | Collision for dense or scanned meshes is built by hand from simple shapes. Automatic trimesh colliders are not used on them | H |
| GAM-03.14 | Queries that run every tick use the `*_into` methods with reused objects, and only their return value decides whether there was a hit | M |
| GAM-03.15 | Hordes use `MultiMesh` with animation baked into textures, a spatial hash and no bodies. Phase advances with distance per instance, and `custom_aabb` covers the arena | H |
| GAM-03.16 | `AnimationTree` blends clips, and procedural layers are `SkeletonModifier3D` nodes after it. Makima is set only on clips with sparse keys | M |
| GAM-03.17 | 3D textures use VRAM compression and mipmaps. Streaming has a memory budget for the smallest supported card. `.godot/` is never committed | M |
| GAM-03.18 | Bright `Trail3D` effects use a custom HDR material, because its own colour stops at 1.0. Every trail has a limited lifetime or length | M |
| GAM-03.19 | A gate scene loads every script, scene, shader and model and fails on any logged error. `--check-only` without `--script` and the exit code of `--import` are not evidence | H |
| GAM-03.20 | LOW, HIGH and ULTRA tiers own shadow size, occlusion, GI and depth of field, which stays subtle. Median and 95th percentile frame time per tier come from an exported release build | H |

Unreal Engine 5.x (preventive baseline, not run):

| ID | Rule | Sev |
|---|---|---|
| GAM-04.1 | The engine version, light path and Substrate state are recorded. C++ owns rules and systems, Blueprints compose, and tuning values live in DataAssets | H |
| GAM-04.2 | One unbound `PostProcessVolume` owns exposure, which is manual or bounded by recorded EV100 limits. Free automatic exposure is not used, because it hides flat light | H |
| GAM-04.3 | One light path per project: Lumen, or a `SkyLight` with HDRI and baked light. The `SkyLight` is the only fill, and by day the grey card ratio is 3 or more with exposure fixed | H |
| GAM-04.4 | Rooms are built for Lumen: walls at least 10 cm thick, separate modular pieces, and no pink areas on large surfaces in the Surface Cache view | H |
| GAM-04.5 | Contact comes from Virtual Shadow Maps on Nanite geometry. `Contact Shadow Length` is for conventional shadow maps. Lights have a recorded source angle or radius | M |
| GAM-04.6 | The filmic ACES tone mapper is the only tone curve. No post-process material or LUT repeats it, and bloom is added after the light ratio is right | M |
| GAM-04.7 | Props use Material Instances of a few master materials. A new graph needs a reason, and static switches are kept few | H |
| GAM-04.8 | Coated finishes match the project's Substrate state, and a varnished import is checked in the engine. Converting materials to Substrate is one decision for the whole project | M |
| GAM-04.9 | Meshes pass `apply_studio_finish`, and roughness and albedo vary on large surfaces | H |
| GAM-04.10 | GLB import is automated through Interchange with editor Python, from uncompressed files. The log shows sizes in metres and no failed file | H |
| GAM-04.11 | Nanite is on for dense static meshes and modular architecture, and the exceptions are listed | M |
| GAM-04.12 | Repeated props and crowds use instanced components with custom data, `InstancedStaticMeshComponent` by default. Hundreds of actors are not a crowd system | H |
| GAM-04.13 | Collision for dense or scanned meshes uses simple shapes, never complex collision as simple | H |
| GAM-04.14 | Chaos uses sub-stepping with recorded limits. It is not a fixed clock: rules that need equal results accumulate their own fixed step, and hit handling ignores repeated events | H |
| GAM-04.15 | Actors do not tick by default. Work in `Event Tick` across dozens of Blueprints moves to events, timers or one manager | H |
| GAM-04.16 | Depth of field uses `CineCameraComponent` with physical values and stays slight during play. Camera cuts are flagged | M |
| GAM-04.17 | Each visual feature has a frame budget, with median and 95th percentile per tier from a packaged Test build on named hardware | H |

Skill index:

| Skill | Owns |
|---|---|
| `web-game-dev` | the same visual targets in Three.js |
| `desktop-release` | installers, signing, updates and artifact freshness, when installed |
| `machine-budget` | the first Bevy build and any full rebuild: check free RAM and disk, cap the jobs |
| `performance-benchmarking` | reproducible frame-time measurements and budgets |
| `test-integrity`, `test-evidence` | headless simulation tests and cache tests |
| `ip-dmca` | licences of HDRIs, models, textures, fonts and sounds |
| `design-baseline`, `accessibility-review` | menus, HUD, reduced motion and input remapping |

## Detection

- `grep -rnE 'Camera3d|Mesh3d|StandardMaterial|Window' <simulation source>`: the simulation should return nothing.
- `grep -rnE 'add_systems\(Update' <source>`: read each system for movement, damage, timers or spawning.
- `grep -rnE 'GlobalAmbientLight|AmbientLight|EnvironmentMapLight|Exposure|Tonemapping|Msaa' <source>`
- `grep -rnE '\.add\(' <source>`: `Assets::add` inside systems that run every frame.
- `npx gltf-transform inspect <file.glb>`: `extensionsUsed` against GAM-02.9.
- `cargo tree -i bevy` and `cargo tree -d`: one Bevy version.
- Run the game once and read the log for `SSAO`, `not loaded`, `Msaa` and asset loader errors.
- Godot: `grep -nE 'physics_engine|contact_shadow|multi_bounce|streaming|untyped_declaration|rendering_method' project.godot`; a missing line means the default, which is off or not Jolt.
- Godot: `grep -rnE 'ambient_light_source|tonemap_mode|glow_hdr_threshold|sdfgi_enabled|create_trimesh|intersect_ray\(' --include=*.gd --include=*.tscn --include=*.tres .`
- Unreal: `grep -nE 'DynamicGlobalIllumination|ReflectionMethod|Shadow.Virtual|AutoExposure|Substrate|bSubstepping' Config/DefaultEngine.ini`
- Unreal: `grep -rnE 'bCanEverTick *= *true|SpawnActor' Source/`, then open the Blueprints that use `Event Tick`.

## Fix Recipes

New project, in this order:

1. Pin Bevy and the physics crate, add the Cargo profiles, and keep `Cargo.lock` in version control.
2. Write `SimPlugin` and its headless test before opening a window.
3. Add the view with the camera stack, one sun and one environment map. Measure the light ratio before adding art: set `Tonemapping::None`, take one screenshot with the sun and one without, convert a floor pixel to linear and divide.
4. Export the first asset through `blender_polish.py` and load it.
5. Add the cache when a generated asset takes noticeable time, not before.

Existing project: light first (ambient off, environment lowered, exposure set last), then contact, materials, geometry, and finally schedules and cache. Take a screenshot from the same camera after each step.

Asset route:

```bash
blender -b --factory-startup --python-exit-code 1 --python make_crate.py   # writes assets/crate.glb, imports blender_polish
npx gltf-transform inspect assets/crate.glb                                # no unsupported extension
```

The GLB from `blender_polish.py` loads as it is. To shrink a release, compress textures with Bevy's asset processor or ship the build in a compressed installer.

Physics crate: `avian3d` by default, because it uses Bevy's own `Transform`, schedules and ECS data. Choose `bevy_rapier3d` when the project shares Rapier code or scenes with a web version. Do not mix them.

Godot, new project: copy the settings, gate, clearcoat plugin and stage from `references/godot.md`, pass the gate and the light probe, then import the first asset. Existing project: turn on the gate first, then correct light, contact, materials and geometry in that order.

Unreal, new project: decide light path and Substrate, fix the exposure, measure the grey card in an empty level, then import the first asset with the script in `references/unreal.md`. Existing project: exposure first, because automatic exposure hides every other change.

## Verification

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, with real counts in the report.
- [ ] The headless test runs with no GPU and gives the same result at 30 and 240 frames per second.
- [ ] The log has no SSAO, `Msaa` or asset loader warning on the reference GPU.
- [ ] The grey card ratio is 3 or more for each daytime scene.
- [ ] `blender -b --factory-startup --python-exit-code 1 --python blender_polish.py -- --self-test` ends with `OK`.
- [ ] No GLB in `assets/` uses an extension listed in GAM-02.9.
- [ ] The cache test covers a hit, a new generator version and a damaged file. Deleting the cache folder changes only loading time.
- [ ] Screenshots from the same camera, before and after, still and in motion.
- [ ] Median and 95th percentile frame time from a release build.
- [ ] Godot: the checklist at the end of `references/godot.md`, with the output of its five commands.
- [ ] Unreal: the checklist at the end of `references/unreal.md`, and a note of every setting that differed from it.

## Anti-Patterns & Traps

- Running a web asset through the game: meshopt, quantized or WebP files that look perfect in the browser fail to load in Bevy.
- Copying a Bevy example from another version. Component and field names change in every release; check the table in `snippets.md`.
- Leaving the default ambient light on beside an environment map. The scene is lit twice and looks flat.
- Judging performance from a `dev` build, or shipping one.
- Moving a character in `Update` and physics in fixed time: movement jitters, and results depend on the frame rate.
- `MinimalPlugins` in tests with physics but without the asset, mesh and transform plugins that the physics crate needs.
- Caching by file name only. After the generator changes, players keep the old asset for ever.
- Committing generated textures "to save time" instead of caching them.
- Taking the first screenshot too soon. Bevy compiles shaders in the background, so an unoptimized build can show only the clear colour for several seconds. Wait for the scene before judging it.
- Linking the game and its tests at the same time on a machine with little memory. If the linker fails with no code error, build one target at a time with `-j 1` before changing anything.
- Adding `Bloom` to hide weak lighting. Fix the light ratio first.
- Godot: trusting the material seen in Blender. The varnish is gone after import unless the project restores it.
- Godot: running `godot --headless --check-only` alone and reporting that the scripts are valid.
- Godot: characters that walk backwards, because glTF faces `+Z` and `look_at` points `-Z` unless `use_model_front` is true.
- Godot: SDFGI left on in a scene with baked lightmaps.
- Unreal: judging contrast with automatic exposure on.
- Unreal: a whole room exported as one mesh, then blaming Lumen for the leaks.
- Unreal: calling sub-stepping a fixed time step.

## Remediation Prompt

`prompts/remediation/53-desktop-game-dev.md` for Bevy, `prompts/remediation/54-godot-game.md` for Godot, `prompts/remediation/55-unreal-game.md` for Unreal.
