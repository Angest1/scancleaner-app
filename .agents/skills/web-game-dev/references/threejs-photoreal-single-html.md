# Photorealistic Procedural Three.js and Single-HTML WebGL2

Contracts for scenes built without external assets, in a modular project or in one `.html` file. They apply to any genre. The code is [photoreal-starter.html](photoreal-starter.html): a complete page that was run at all three quality levels with `three` 0.187.0. This file explains the rules and the traps, and does not repeat the code.

## How to use the starter

1. Copy the file into the project. Do not retype it: a copy costs no tokens and loses no detail.
2. Serve it (`npx http-server .` or any static server) and open it over `http://localhost`.
3. Read only the module you will change. List them with `grep -n '// =====' photoreal-starter.html`.
4. Replace the room, the creature and the rules. Keep the contracts below.

| Module | Holds | Modular project |
|---|---|---|
| `CONFIG` | quality presets, light values, seeded random, `file://` notice | `config.ts` |
| `TextureFactory` | tileable noise, Sobel normals, PBR sets, `Materials` | `textures.ts` |
| Geometry | `roundedBox`, `slab`, `Loft`, `solveJoint` (two-bone IK) | `geometry.ts` |
| `Environment` | renderer, IBL, sun, room, contact blobs | `environment.ts`; use the renderer in `snippets.md` with `postprocessing` |
| `AudioEngine` | synthesized impacts and steps, mute | `audio.ts` |
| Shell fur | `furCoat` | `fur.ts` |
| `CharacterController` | input, movement rules, procedural pose | `creature.ts` |
| `HordeSystem` | `SpatialHash`, `Horde` | `horde.ts` |
| `Feel, PostFX & HUD` | hitstop, shake, particles, camera, composer, telemetry | `feel.ts`, `camera.ts`, `postfx.ts`, `hud.ts` |
| `MainLoop` | fixed step and interpolation | `main.ts` |

## 1. Geometry

- Props: `roundedBox` for blocks, `slab` (bevelled `ExtrudeGeometry`) for tops, rugs and panels, and `LatheGeometry` through a spline for anything turned. Use 1 to 6 cm bevels at furniture scale, with 3 segments.
- Creatures: one `Loft` for the whole trunk, from rump to nape, with an elliptical radius per position. Move the control points each frame and the skin bends as one piece.
- Limbs: one `Loft` from hip to toe through the joint that `solveJoint` returns. A knee made of two cylinders and a sphere always shows a seam.
- Overlap separate parts (head on neck, ear on head) inside the fur or the skin, never edge to edge.
- `Loft` needs an `up` vector that is never parallel to the curve. Use X for a leg that ends in a forward toe. A parallel vector gives `NaN` normals and a black mesh.

## 2. Procedural PBR textures

- One height field drives albedo, roughness and normal, so a groove is dark, rough and dented in the same place. Three unrelated noises look like dirt on glass.
- Noise wraps at its period. Any integer number of repeats tiles without a seam.
- `map` uses `SRGBColorSpace`. `roughnessMap` and `normalMap` use `NoColorSpace`. Roughness is the green channel.
- `relief` scales the Sobel result with texture size, so 512 and 1024 look alike. Judge relief at playing distance: plank gaps and plaster grain are usually two to four times too strong at first.
- Set `repeat` from real sizes: a floor plank is 10 to 25 cm wide, not 80.

| Surface | Roughness | Material |
|---|---|---|
| Cloth, rug | 0.85 to 0.95 | `MeshPhysicalMaterial`, low `sheen` |
| Plaster | 0.78 to 0.95 | `MeshStandardMaterial` |
| Worn wood | 0.48 to 0.85 | `MeshStandardMaterial` |
| Marble, ceramic | 0.18 to 0.34 | `MeshPhysicalMaterial`, `clearcoat` 1 |
| Brushed steel | 0.22 to 0.46 | `metalness` 1, `anisotropy` 0.7 |
| Eyes, wet nose | 0.25 | `clearcoat` 1, `clearcoatRoughness` 0.02 |

## 3. Light, colour and contact

- The environment comes from `PMREMGenerator` (`RoomEnvironment` or your own studio scene) and is the only fill. The starter measures 3.2 with `measureKeyFill`; at a slightly higher environment intensity it measured 2.7 and failed.
- `renderer.toneMapping = AgXToneMapping` with `OutputPass` is one tone mapping step: Three skips the curve while it draws into a render target, and `OutputPass` applies it. Do not add another curve in a custom shader.
- Use `PCFShadowMap`. `PCFSoftShadowMap` no longer exists in current Three.js: it logs a warning and falls back. In versions that still have it, it is a valid choice.
- Fit the shadow box to the active area. The starter uses `bias` -0.0003 and `normalBias` 0.03 for a 27 m box; check for acne on grazing surfaces and for gaps under feet.
- Give `GTAOPass` the depth of the main pass with `setGBuffer(depth)`. By default it draws the scene again with an override material, which ignores fur `discard` and vertex animation: the crowd gets occlusion in the wrong place, and draw calls double.
- Soft contact blobs stay on at every level. They are the only contact on `LOW`.
- Bloom threshold is 1.05 in linear HDR. A material glows because its `emissiveIntensity` is high, not because the threshold is low.

## 4. Shell fur

- All shells are one `InstancedMesh` of the skin, and `gl_InstanceID` gives the layer: one draw call per coat.
- Patch `MeshStandardMaterial` with `onBeforeCompile` instead of writing a `ShaderMaterial`, so the fur keeps sun, shadows, IBL, fog and tone mapping.
- Each strand is a cell of the UV grid with its own seed: an offset, a length and a radius that shrinks towards the tip. `discard` cuts the rest. Cells shift with height, so strands lean along the body.
- Roots darken to about 0.4 of the albedo. This self-shadowing gives the depth, more than the number of layers.
- The rim term lives in the fur shader and nowhere else (GAM-01.14).
- Shells do not cast shadows; the skin under them does.
- Density X must be an integer, or the seam under the belly shows.
- Foliage uses the same pattern with cards: `alphaTest`, phase from world position, and a matching depth material.

| Level | Shells | Shadow map | Textures | GTAO and bloom | Crowd |
|---|---|---|---|---|---|
| `LOW` | 0 | 1024 | 512 | off | 150 |
| `HIGH` (default) | 5 | 2048 | 512 | on | 400 |
| `ULTRA` | 7 | 4096 | 1024 | on | 800 |

`HIGH` and `ULTRA` are mandatory. `LOW` keeps the page usable on integrated graphics and phones.

## 5. Crowds

- One `InstancedMesh` for body, limbs and tail. An attribute per vertex says which limb it belongs to and how much it moves.
- The gait phase is accumulated on the CPU from the distance each member covers. `time * speed` in the shader makes the legs jump whenever the speed changes.
- The material and `customDepthMaterial` share the same vertex patch, or shadows stay still while bodies walk.
- `SpatialHash` rebuilds with a counting sort in typed arrays: no allocation per step. Test it against a brute-force search on real positions.
- Members are circles on the ground. Only the ones in the player's cells are tested against the player.
- Rigid bodies are for a few hero objects, never for each member.

## 6. Motion and game feel

Procedural motion:

- [ ] Stride length follows speed, and a planted foot moves back at exactly body speed. Easing during stance makes feet slide.
- [ ] Diagonal legs move together in a trot. The body bounces twice per cycle.
- [ ] The spine flexes and the body leans into turns. Low grip lets it drift.
- [ ] Idle: breathing, slow glances, ear twitches and a tail that arrives late. The head turns to the closest visitor.

Anti-stiffness:

- [ ] Hitstop of 40 to 90 ms, on heavy impacts only and never chained. A dash through a crowd hits on every step: without a rest time the game freezes for a third of a second.
- [ ] One 0 to 1 power value sets shake, particle count and pitch of the sound. Shake grows with the square of the accumulated trauma.
- [ ] Particles leave in the direction of the hit: dust, sparks or debris.
- [ ] The camera uses a damped follow that does not depend on the frame rate, with a small lead in the direction of travel.
- [ ] Against a wall the camera rises instead of entering the player or the wall. It comes closer at once and returns slowly.
- [ ] Hitstop stops the simulation clock only. Camera, particles and menus go on.
- [ ] `prefers-reduced-motion` disables shake and hitstop.

## 7. Single-HTML mode

- An `importmap` pins exact versions (`three@0.187.0`), never `latest` or a range. The core and `three/addons/` use the same version.
- Everything else is inside the file: GLSL, textures, geometry and sound.
- The CDN is for prototypes. It sends the visitor's address to a third party, and the page fails without a network. Before publishing, copy the Three.js files next to the page and point the `importmap` to them.
- `file://` blocks pointer lock and local modules in some browsers. The page shows a notice; dragging still turns the camera.
- Audio starts on the first key or click. The mute button is always visible and reports its state with `aria-pressed`.
- Telemetry stays small: `60 FPS | 89 draw calls | 400 instances`. Set `renderer.info.autoReset = false` and reset it once per frame, or it shows only the last pass. Count frames against real time, because a clamped delta hides slow frames.
- Changing quality reloads the page. It is simpler and safer than rebuilding shaders, textures and targets in place.

### Two-pass rule

When a prototype passes about 1,500 lines, or the first version comes out with less detail than asked, do not generate the whole file again.

1. **Pass 1**: engine, light, room, interface and a playable loop, with the starter's creature as the hero. It runs and has no stubs.
2. **Pass 2**: edit only the hero or creature, its shaders and its textures. Everything else stays byte for byte the same.

If either pass would be cut short, stop at a module boundary with a working page and say what is missing.

## 8. Verification

- [ ] The page loads with no console errors at `HIGH` and `ULTRA`, and at `LOW` when it exists.
- [ ] `measureKeyFill` (in `snippets.md`) returns 3 or more.
- [ ] Lofted meshes have no `NaN`, unit normals and triangles that face outwards.
- [ ] Planted feet move less than 2 % of the distance travelled.
- [ ] Spatial hash and brute force find the same neighbours.
- [ ] With the player against each wall, the camera stays inside the room.
- [ ] One dash through the crowd causes one hitstop. With reduced motion there is none.
- [ ] Median and 95th percentile frame time per level, with the GPU and resolution named.
- [ ] Screenshots from the front, from the side while running, and during an impact.
- [ ] No `TODO`, stub or empty function remains.

Measured with the starter on a Radeon RX 5500 XT at 1024 by 768, with the machine idle and waiting for the GPU on every frame: `LOW` 4.9 ms median and 6.2 ms at the 95th percentile, `HIGH` 10.6 and 14.1, `ULTRA` 13.8 and 19.3. Use these as a reference, not as a promise for other machines. An embedded browser pane can cap WebGL pages at 30 FPS: compare with a page that draws one cube before blaming the scene.
