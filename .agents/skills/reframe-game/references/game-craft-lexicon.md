# Game Craft Lexicon

Read one section at a time: search for its `{#anchor}`. Values are starting points to expose as constants and tune by playing, not final answers.

| Anchor | Read it for |
|---|---|
| `#movement` | control, jumps, input forgiveness |
| `#combat-juice` | hits, weapons, enemy attacks |
| `#camera` | camera motion and visual readability |
| `#fair-cheating` | hidden rules that favour the player |
| `#audio` | reactive sound |
| `#ui-ux-arch` | HUD, perceived speed, system architecture |
| `#presets` | starting sets by genre |

**Units.** Times are in milliseconds of simulation time. At a 60 Hz fixed step one tick is 16.7 ms: round windows to whole ticks and never count rendered frames.

**Engine notes.** They apply to every section:

| Concern | Three.js / WebGL | Godot | Unreal Engine | Rust / ECS |
|---|---|---|---|---|
| Fixed step | own accumulator, clamp the frame delta to about 100 ms | `_physics_process` with physics interpolation on | substepping or async physics; do not put rules in a variable `Tick` | `FixedUpdate` schedule (Bevy) or own accumulator |
| Pooling | `InstancedMesh` plus a free list; reuse vectors, garbage collection causes spikes | reuse nodes or `MultiMesh`; the cost is instancing and the scene tree. C# also pays garbage collection | Niagara pooling and actor pools | no garbage collector, but mass spawn and despawn still costs: reuse or batch |
| Hitstop | scale the simulation delta of the entities involved, not the render loop | `Engine.time_scale` is global; prefer a per-entity scale | `CustomTimeDilation` per actor | a time-scale component per entity |
| Neighbour queries | typed arrays keyed by cell | own grid; physics areas only for small counts | own grid or overlaps on a dedicated channel | a grid resource rebuilt each step |

## Movement, control and input forgiveness {#movement}

Derive the jump from design values: with height `h` and time to apex `t`, gravity is `2h / t^2` and take-off speed is `2h / t`.

| Technique | Solves | Starting values | Implementation and trap |
|---|---|---|---|
| **Coyote Time** | the player pressed jump just after leaving the ledge | `coyoteTimeMs = 80-120` | Count from the last grounded tick. Trap: clear it on jump, or it grants a double jump |
| **Jump / Input Buffering** | an input a moment too early is lost | `inputBufferMs = 100-150` | Store the action with a timestamp and consume it once when it becomes legal. Trap: old inputs firing after a stun or menu; clear on state change |
| **Variable Jump Height (Jump Cut)** | every jump has the same height | `jumpCutMultiplier = 0.4-0.5` on upward speed at release | Apply once and only while rising. Trap: with a buffered jump, check whether the button is already released |
| **Apex Gravity Modifier (Hang Time)** | no control at the top of the jump | gravity `x0.5` while `abs(vy) < 10%` of take-off speed | Add slight air acceleration at the apex. Trap: a wide threshold feels like floating |
| **Asymmetric Gravity (Fast Fall)** | the jump feels floaty | `fallGravityMultiplier = 1.5-2.0`, plus a maximum fall speed | Change gravity when `vy < 0`. Trap: without a terminal speed the body can tunnel through thin floors |
| **Corner Correction (Head Bonk Nudge)** | the head clips a corner and the jump dies | nudge up to `15-25%` of body width | Cast from both head corners; move sideways only if one side is free. Trap: never push into another collider |
| **Ledge Forgiveness / Mantle Snap** | a jump falls short by a few centimetres | snap within `0.2-0.35 m` of the edge, mantle in `150-250 ms` | Needs free space above and input toward the ledge. Trap: grabbing ledges while the player tries to drop |
| **Turnaround Acceleration Boost** | reversing direction feels like ice | acceleration `x1.5-2.5` when input opposes velocity | Use the dot product of input and velocity. Trap: applying it in the air removes commitment to the jump |
| **Deadzone & Response Curves** | stick drift, or aim too twitchy | radial inner `0.12-0.20`, outer `0.95`, exponent `1.5-2.0` | Rescale after the deadzone so output starts at 0. Trap: a per-axis deadzone snaps to the axes |
| **Magnetism / Soft Lock-On (Aim Assist)** | near misses that looked like hits | cone `15-25` degrees, turn assist up to `30%` of the error | Score targets by angle, then distance, and keep the current one with a bonus. Trap: switching target each tick; disable or reduce it for mouse aim |
| **Invisible Wall Sliding** | the player sticks to walls and props | keep `90-100%` of tangential speed | Project velocity on the contact plane, repeat for 2 or 3 contacts. Trap: friction on the player collider cancels the slide |

## Combat, juice and impact {#combat-juice}

Juice confirms an event that already works. Get the timing right with grey boxes first. Shake, flash and hitstop need a reduced-motion option.

| Technique | Solves | Starting values | Implementation and trap |
|---|---|---|---|
| **Hitstop / Hitlag (Freeze Frames)** | hits have no weight | light `0-30 ms`, critical `25-45 ms`, heavy `50-90 ms` | Freeze attacker and victim, not the world, and keep buffering input. Trap: freezing on every hit of a crowd breaks the rhythm |
| **Impact Frames** | the key hit does not stand out | `1-2` high-contrast frames, at most `3` per second | Swap to a flat two-tone material or full-screen pass. Trap: repeated flashes are a photosensitivity risk |
| **Anticipation / Active / Recovery Frames** | attacks have no readable rhythm | light `80/60/150 ms`, heavy `300/100/400 ms` | Keep the three phases as data that drives both animation and hitbox. Trap: timing taken from the animation clip changes when an artist edits it |
| **Animation Canceling (Cancel Windows)** | the character ignores the player during recovery | cancel to dodge or parry from `30-50%` of recovery | List the allowed exits per phase. Trap: cancelling active frames removes all risk |
| **Hitbox vs. Hurtbox Asymmetry** | hits feel unfair | player hurtbox `80-90%` of the body, player hitbox `110-120%` of the weapon | Separate layers for attack and damage volumes. Trap: sweep the weapon between ticks or fast swings miss |
| **Invincibility Frames (i-Frames)** | damage arrives several times at once | dodge `200-300 ms`, after a hit `500-800 ms` | A timer on the hurtbox owner, visible to the player. Trap: covering the whole dodge removes the need for timing |
| **Hit Flash & Entity Micro-Shake** | it is not clear who was hit | flash `60-100 ms`, offset `2-5 cm` for `80-120 ms` | Drive a shader uniform or per-instance attribute; move the visual child only. Trap: shaking the collider moves the simulation |
| **Directional Knockback & Hitstun** | enemies do not react | impulse `3-8 m/s` decaying in `150-250 ms`, hitstun `150-350 ms` | Push along attacker to victim, scaled by mass. Trap: endless stun; shorten each consecutive hit |
| **Squash and Stretch** | motion looks rigid | scale `0.8-1.2`, recover in `100-200 ms` | Preserve volume: if Y is `s`, X and Z are `1 / sqrt(s)`. Trap: scaling the physics body |
| **Smear Frames & Weapon Trails** | fast swings disappear | trail life `80-150 ms`, `8-16` segments | Ribbon mesh between hilt and tip, only in active frames. Trap: a trail outside active frames lies about the hitbox |
| **Telegraphing (Enemy Anticipation)** | damage seems to come from nowhere | `400-600 ms` normal, `800-1200 ms` for heavy or area attacks | Combine pose, sound and ground marker; stop tracking the player `100-200 ms` before impact. Trap: colour as the only cue |
| **Super Armor / Poise** | large enemies are stun-locked | poise `30-100`, refill after `2-4 s` without hits | Subtract poise per hit and stagger at 0. Trap: no feedback while it holds looks like a broken hit |
| **Persistent / Linger Decals** | the fight leaves no trace | life `10-20 s`, cap `64-128`, fade `1-2 s` | Ring buffer that recycles the oldest. Trap: no cap, overdraw grows until the frame rate falls |

## Camera and visual readability {#camera}

| Technique | Solves | Starting values | Implementation and trap |
|---|---|---|---|
| **Trauma-Based Screen Shake** | shake feels random or abrupt | add `0.2-0.6` trauma per event, cap `1`, decay `1.0-1.5` per second, up to `0.3 m` and `3` degrees | Amplitude is `trauma^2` or `trauma^3` times Perlin or Simplex noise. Trap: white noise per frame looks like a fault and depends on the frame rate |
| **Camera Look-Ahead** | the player cannot see where they are going | lead `1-2.5 m` toward velocity or aim, `300-500 ms` smoothing | Smooth the offset, not the final position. Trap: it whips on quick reversals; add a small threshold |
| **Camera Deadzone & Spring Damping** | the camera is nervous or lags | deadzone `5-10%` of the screen, half-life `80-150 ms` | Critically damped spring: `a = -w^2 * x - 2 * w * v`. Trap: `lerp(a, b, 0.1)` per frame changes with the frame rate |
| **Dynamic FOV Punch** | speed and power are not felt | `+5-10` degrees, in `80 ms`, out `250-400 ms` | Drive it from dash, sprint or heavy hits and combine by maximum, not by sum. Trap: motion sickness; provide a slider |
| **Silhouette & Value Hierarchy** | the player loses the character in the scene | value difference of `20-30%` between actors and ground | Check a greyscale, blurred screenshot. Trap: saturated scenery competing with enemies |
| **Rim Lighting / Fresnel Highlight** | dark actors merge with dark backgrounds | exponent `2-4`, intensity `0.3-0.8` | One owner for the rim, stronger on interactive actors. Trap: a rim on everything separates nothing |
| **Color-Coded Affordances & Leading Lines** | the player does not know what is usable or where to go | `1` reserved hue per meaning, at most `5` meanings | Pair each hue with a shape or icon and point light and geometry at the goal. Trap: using the reserved hue as decoration |
| **Occlusion Dithering / X-Ray Silhouette** | walls and trees cover the character | fade to `20-35%` coverage in `150-200 ms` | Cast from camera to character; discard pixels with a Bayer pattern to avoid transparency sorting. Trap: flicker at the edge; keep it faded `200 ms` more |

## Fair cheating: hidden rules that favour the player {#fair-cheating}

Keep them out of competitive multiplayer and out of any mode with prizes. Never apply them to paid random items.

| Technique | Solves | Starting values | Implementation and trap |
|---|---|---|---|
| **Last-HP Forgiveness (Guts / Magic Pixel)** | sudden deaths from high health | above `25%` health a hit leaves `1 HP`, cooldown `20-30 s` | Resolve it in the damage function, once. Trap: damage over time cancels it in the next tick; add `300-500 ms` of protection |
| **Non-Linear Health Bar** | fights lack close calls | the last `25%` of the bar holds `35-40%` of real health | Map real to shown health in one monotonic function. Trap: showing the real number beside the bar |
| **First-Shot Miss Grace** | ranged damage before the player can react | first shot misses, then accuracy rises over `0.5-1.0 s` | Aim visibly beside the player so the miss informs. Trap: resetting it each time line of sight breaks |
| **Off-Screen Aggression Throttling (Attack Tokens)** | attacks from many enemies or from behind | `maxAttackTokens = 2-3`, off-screen enemies wait `+0.5-1.0 s` | A director lends tokens; the rest circle or feint. Trap: a token held by a dead or stunned enemy; release it on every exit and by timeout |
| **Pseudo-Random Distribution (PRD / Pity Timer)** | long bad streaks | nominal `25%`: start near `8.5%` and add the same per failure; pity at `2-3x` the expected tries | Chance is `C * n` for attempt `n`; reset on success; store it per effect. Trap: using the nominal rate as `C` raises the real rate |
| **Rubber Banding / Dynamic Difficulty Adjustment (DDA)** | the player is bored or stuck | adjust `5-10%` per step, total within `+-20%`, over `30-60 s` | Change spawn pace or drops before damage. Trap: a visible adjustment punishes playing well |

## Reactive audio {#audio}

| Technique | Solves | Starting values | Implementation and trap |
|---|---|---|---|
| **Pitch & Volume Randomization** | repeated sounds tire the ear | pitch `+-5-8%`, volume `+-1.5 dB`, `3-5` samples without immediate repeat | Limit to `4-8` voices per sound and `40-80 ms` between starts. Trap: random pitch on musical or alert sounds that must be recognised |
| **Audio Ducking / Sidechaining** | important sounds are buried | music `-6 to -9 dB`, attack `20-50 ms`, release `300-600 ms` | Use mixer buses with priorities. Trap: a fast release pumps audibly |
| **Velocity-Scaled Audio** | light and strong impacts sound the same | map `10-100%` of impact speed to `-18-0 dB` and pitch `0.9-1.1` | Ignore contacts below a threshold. Trap: resting bodies firing sounds on every tick |
| **Escalating Combo Pitch** | chains give no sense of growth | `+1` semitone per hit, cap `8-12`, reset after `1.0-1.5 s` | Playback rate is `2^(n / 12)`. Trap: without a cap it becomes shrill |
| **Spatial Audio & Occlusion** | the player cannot locate a threat | full volume to `2 m`, silent at `30-40 m`, occluded low-pass `800-1500 Hz` | One ray per important source at `5-10 Hz`, smoothed. Trap: rays for every source on every frame |

## UI, perceived performance and system architecture {#ui-ux-arch}

| Technique | Solves | Starting values | Implementation and trap |
|---|---|---|---|
| **Perceived Latency & Optimistic UI** | orders seem ignored | response within `100 ms`, progress shown after `400 ms` | Show the pending state at once, then confirm or roll back with a reason. Trap: no path for a rejected order |
| **Progressive Disclosure & Information Scent** | the panel overwhelms the player | `5-7` primary values, detail within `1-2` actions | Label the way to more detail with what it contains. Trap: hiding what is needed to decide now |
| **Diegetic UI** | eyes leave the action to read the HUD | `1-3` critical states on the character or weapon | Glow, posture or a ring near the feet. Trap: it needs an accessible duplicate for colour-blind or low-vision players |
| **Damage Number Aggregation & Springs** | floating numbers cover the screen | merge hits within `150-250 ms` per target, cap `20-30` visible, spring settles in `200-300 ms` | Add to the live number and re-trigger its spring. Trap: one text object per hit |
| **Graceful Degradation (Adaptive Quality)** | frame rate collapses in heavy scenes | step down when p95 exceeds the budget for `1 s`, step up after `5-10 s` with `20%` spare | Lower particles, shadows and resolution before gameplay. Trap: no hysteresis makes quality oscillate |
| **Fixed Timestep + Render Interpolation** | physics and timing change with the frame rate | `50-60 Hz` for action, `10-20 Hz` for economy, at most `5` steps per frame | Accumulate time, simulate whole steps, draw between the last two states. Trap: no step limit causes a spiral of death |
| **Object Pooling** | spikes when many things appear or vanish | prewarm the measured peak plus `25%`, with a hard cap | Reset all state on release. Trap: old references to a recycled object; use an index plus generation |
| **Spatial Partitioning (Quadtree / Spatial Hash Grid)** | neighbour checks grow as O(N^2) | cell size `1-2x` the usual query radius | Hash grid for moving crowds of similar size, quadtree for uneven or static maps. Trap: query neighbour cells too |
| **FSM / Behavior Trees / Utility AI** | AI is a tangle of flags | FSM up to about `8` states, tree above that, utility for choosing among many goals; think at `5-10 Hz` | Stagger thinking across agents and keep transitions as data. Trap: mixing decisions with animation state |
| **Liveness, Deadlock Freedom & Determinism** | softlocks: a boss, room or queue that never advances | every wait has a timeout of `5-15 s` and a fallback state; seeded random | Test that every state reaches an exit even if a target dies, a path fails or an event is lost. Trap: a door that waits for an enemy that fell off the map |
| **Client-Side Prediction & Rollback Netcode** | online control feels delayed | input delay `1-3` ticks, rollback up to `7-8` ticks at `60 Hz` | Needs a deterministic step and cheap snapshots; the server stays the authority. Trap: replaying sounds and particles while re-simulating |

## Presets by genre {#presets}

Start from the closest preset, then drop what the game does not need. Every technique in bold is defined in the sections above under the same name.

### Preset A — `Horde / Roguelite 3D`

Agile combat against crowds, with progress by waves or rooms.

#### Core Feel

- **Off-Screen Aggression Throttling (Attack Tokens)**: `maxAttackTokens = 2-3` at the same time.
- **Hitstop / Hitlag (Freeze Frames)**: `25-45 ms` only on criticals and kills, `0 ms` on minor hits.
- **Hit Flash & Entity Micro-Shake**: flash `80 ms`, offset `3 cm`.
- **Magnetism / Soft Lock-On (Aim Assist)**: cone `15-25` degrees.
- **Escalating Combo Pitch**: `+1` semitone per kill, cap `12`, reset after `1.2 s`.
- **Last-HP Forgiveness (Guts / Magic Pixel)**: above `25%` health, cooldown `30 s`.
- **Pseudo-Random Distribution (PRD / Pity Timer)**: on drops and criticals, `C = 8.5%` for a nominal `25%`.

#### Architecture and Performance Guardrails

- **Spatial Partitioning (Quadtree / Spatial Hash Grid)**: hash grid for collisions and aggro, cell `1-2x` the query radius.
- **Object Pooling**: mandatory for projectiles, particles, XP orbs and damage numbers.
- **Damage Number Aggregation & Springs**: merge within `200 ms`, cap `30`.
- **Graceful Degradation (Adaptive Quality)**: lower particles and shadows first in dense waves.

#### Anti-Patterns

- Long hitstop on every hit of the horde.
- O(N^2) collisions between enemies.
- Creating and destroying meshes or particles each frame, which causes garbage collection spikes.

### Preset B — `Action RPG 3D`

Deliberate combat, classes, exploration by biome and bosses.

#### Core Feel

- **Anticipation / Active / Recovery Frames**: light `80/60/150 ms`, heavy `300/100/400 ms`.
- **Animation Canceling (Cancel Windows)**: to dodge or parry from `40%` of recovery.
- **Invincibility Frames (i-Frames)** `250 ms` in the dodge, with **Jump / Input Buffering** of `120-150 ms`.
- **Hitstop / Hitlag (Freeze Frames)** `50-90 ms` on heavy hits, with **Impact Frames** of `1-2` frames.
- **Telegraphing (Enemy Anticipation)**: `500 ms` normal, `1000 ms` for boss area attacks.
- **Trauma-Based Screen Shake**: `0.3` trauma on heavy hits, `0.6` on boss slams, decay `1.2` per second.
- Readability: **Silhouette & Value Hierarchy** with `25%` value difference, **Rim Lighting / Fresnel Highlight** at `0.5`, and **Occlusion Dithering / X-Ray Silhouette** at `30%` coverage.

#### Architecture and Performance Guardrails

- **FSM / Behavior Trees / Utility AI** with **Liveness, Deadlock Freedom & Determinism**: no boss, phase or room transition can stay blocked; timeout `10 s`.
- **Fixed Timestep + Render Interpolation**: `60 Hz`.
- **Diegetic UI**: stamina and critical charges on the character.

#### Anti-Patterns

- Enemy attacks without a readable telegraph.
- Recovery that can never be cancelled, which makes control clumsy.
- Camera covered by walls or trees without occlusion dithering.

### Preset C — `Simulación / Gestión / Estrategia`

Simulation, management and strategy: maps, fleets, economies, telemetry and a dense HUD.

#### Core Feel

- **Perceived Latency & Optimistic UI**: orders and dispatches answer within `100 ms`.
- **Progressive Disclosure & Information Scent**: `5-7` primary values, detail within `2` actions.
- **Color-Coded Affordances & Leading Lines**: one hue plus icon per state or alert, at most `5`, the same on map and panels.
- **Camera Deadzone & Spring Damping**: half-life `100 ms` on map pan and zoom, zooming toward the cursor.
- **Audio Ducking / Sidechaining** `-6 dB` under alerts, with **Pitch & Volume Randomization** `+-5%` on clicks and a cooldown of `80 ms` for clicks and `2 s` for equal alerts.

#### Architecture and Performance Guardrails

- **Fixed Timestep + Render Interpolation**: `10-20 Hz` ticks separate from rendering. Speeds `1x/2x/4x` run more ticks of the same size, so numbers do not drift.
- **Liveness, Deadlock Freedom & Determinism**: routes and economy never softlock and no queue stays blocked; retry or reroute after `10 s`.
- **Spatial Partitioning (Quadtree / Spatial Hash Grid)**: picking and zone queries.
- **Object Pooling**: visible markers and agents.
- **Graceful Degradation (Adaptive Quality)**: group markers and drop detail when zooming out.

#### Anti-Patterns

- Every metric and submenu on screen from the first turn.
- Economy ticks or unit movement tied to the frame rate.
- Repeated sounds without a concurrency limit.
