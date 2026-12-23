# Desktop Game Snippets

Reference code for `desktop-game-dev`. It was compiled and run on Windows with `bevy` 0.20.1, `avian3d` 0.8.0, `directories` 6.0.0 and `ron` 0.12.3. `bevy_rapier3d` 0.37.0 supports the same Bevy version. In this scene, lit ground measured 4.5 times brighter than shadow. The values are starting points for a scene in metres; the rules that must hold are in `SKILL.md`.

## Contents

1. Names in older Bevy versions
2. Cargo manifest and profiles
3. Simulation plugin
4. View plugin
5. Versioned disk cache
6. Entry point
7. Headless tests
8. GLB check for Bevy

## 1. Names in older Bevy versions

Checked against the source of `bevy` 0.15.3 and 0.20.1. For versions in between, read the migration guide of each release.

| 0.15 | 0.20 |
|---|---|
| `Camera { hdr: true, .. }` | `Hdr` component on the camera |
| `bevy::core_pipeline::experimental::taa::TemporalAntiAliasing`, with `TemporalAntiAliasPlugin` added by hand | `bevy::anti_alias::taa::TemporalAntiAliasing`, plugin included in `DefaultPlugins` |
| `AmbientLight` resource | `GlobalAmbientLight` resource (`AmbientLight` is now a per-camera component) |
| `DirectionalLight::shadows_enabled` | `DirectionalLight::shadow_maps_enabled` |
| `SceneRoot` | `WorldAssetRoot` |
| `Trigger<OnAdd, T>` in observers | `On<Add<T>>` |
| not available | `ContactShadows`, `GeneratedEnvironmentMapLight` |

`Tonemapping::AgX`, `Msaa::Off`, `ScreenSpaceAmbientOcclusion` and `EnvironmentMapLight` keep their names.

## 2. Cargo manifest and profiles

```toml
[dependencies]
bevy = { version = "0.20", features = ["pbr_multi_layer_material_textures"] } # clearcoat textures
avian3d = "0.8"
directories = "6"
half = "2"
ron = "0.12"
serde = { version = "1", features = ["derive"] }

[profile.dev]
opt-level = 1
debug = "line-tables-only"

[profile.dev.package."*"]
opt-level = 3
debug = false

[profile.release]
lto = "thin"
codegen-units = 1
```

The first build is long and uses a lot of memory. Cap it, for example with `cargo build -j 2` on a 16 GB machine, and see `machine-budget`.

## 3. Simulation plugin

```rust
//! Game rules and physics. No camera, light, material or window in here.
use avian3d::prelude::*;
use bevy::prelude::*;

pub const TICK_HZ: f64 = 60.0;

#[derive(Component)]
pub struct Crate;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
            .add_systems(Startup, spawn_level)
            .add_systems(FixedUpdate, push_crates);
    }
}

fn spawn_level(mut commands: Commands) {
    commands.spawn((
        RigidBody::Static,
        Collider::cuboid(20.0, 0.2, 20.0),
        Transform::from_xyz(0.0, -0.1, 0.0),
    ));
    commands.spawn((
        Crate,
        RigidBody::Dynamic,
        Collider::cuboid(1.0, 1.0, 1.0),
        Transform::from_xyz(0.0, 3.0, 0.0),
        TransformInterpolation, // smooth on any display rate
    ));
}

/// Every rule that moves the world runs in `FixedUpdate`, never in `Update`.
fn push_crates(mut crates: Query<&mut LinearVelocity, With<Crate>>, time: Res<Time>) {
    for mut velocity in &mut crates {
        velocity.x += 0.05 * time.delta_secs(); // the fixed delta in this schedule
    }
}
```

## 4. View plugin

In a finished game, replace the generated environment with prefiltered maps:

```rust
EnvironmentMapLight {
    diffuse_map: assets.load("env/studio_diffuse.ktx2"),
    specular_map: assets.load("env/studio_specular.ktx2"),
    intensity: 5_000.0,
    ..default()
}
```

The Khronos glTF IBL Sampler produces both files from an HDRI.

```rust
//! Everything that needs a GPU. Reads the simulation, never writes to it.
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfigBuilder, GeneratedEnvironmentMapLight},
    pbr::{ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::bloom::Bloom,
    prelude::*,
};

use crate::sim::Crate;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        // Image-based light is the only fill. Bevy adds an ambient term by default.
        app.insert_resource(GlobalAmbientLight::NONE)
            .add_systems(Startup, (spawn_camera, spawn_stage))
            .add_observer(dress_crate);
    }
}

pub fn spawn_camera(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(4.0, 2.5, 5.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
        Hdr,
        Exposure { ev100: 13.0 }, // the single owner of exposure
        Tonemapping::AgX,
        Msaa::Off, // required by SSAO and TAA
        ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium,
            ..default()
        },
        ContactShadows::default(),
        TemporalAntiAliasing::default(),
        Bloom::NATURAL,
        GeneratedEnvironmentMapLight {
            environment_map: images.add(crate::cache::studio_cubemap()),
            intensity: 5_000.0,
            ..default()
        },
    ));
}

fn spawn_stage(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(20.0, 0.2, 20.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.35, 0.33, 0.30),
            perceptual_roughness: 0.85,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.1, 0.0),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: light_consts::lux::FULL_DAYLIGHT * 2.0,
            shadow_maps_enabled: true,
            contact_shadows_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            maximum_distance: 80.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-4.0, 5.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// The view reacts to simulation entities; the simulation never names a mesh.
fn dress_crate(
    added: On<Add<Crate>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.entity(added.entity).insert((
        Mesh3d(meshes.add(Cuboid::default())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.7, 0.08, 0.06),
            perceptual_roughness: 0.4,
            clearcoat: 1.0,
            clearcoat_perceptual_roughness: 0.05,
            ..default()
        })),
    ));
}
```

## 5. Versioned disk cache

```rust
//! Versioned disk cache for generated assets.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bevy::{asset::RenderAssetUsages, math::ops, prelude::*, render::render_resource::*};
use serde::{Deserialize, Serialize};

/// Raise it whenever the generator changes its output.
const GENERATOR_VERSION: u32 = 1;
const FACE: u32 = 128;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CacheKey {
    pub generator: u32,
    pub name: String,
    pub size: u32,
    pub seed: u64,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    key: CacheKey,
    bytes: u64,
}

pub fn cache_root() -> Option<PathBuf> {
    directories::ProjectDirs::from("dev", "example", "game")
        .map(|dirs| dirs.cache_dir().join("generated"))
}

/// Return the cached bytes, or generate and store them. A cache that cannot be
/// read or written costs time, never correctness.
pub fn load_or_generate(
    root: &Path,
    key: &CacheKey,
    generate: impl FnOnce() -> Vec<u8>,
) -> Vec<u8> {
    let data = root.join(format!("{}.bin", key.name));
    let manifest = root.join(format!("{}.ron", key.name));
    if let Some(bytes) = read_valid(&data, &manifest, key) {
        return bytes;
    }
    let bytes = generate();
    if let Err(error) = store(root, &data, &manifest, key, &bytes) {
        warn!("asset cache not written: {error}");
    }
    bytes
}

fn read_valid(data: &Path, manifest: &Path, key: &CacheKey) -> Option<Vec<u8>> {
    let found: Manifest = ron::from_str(&fs::read_to_string(manifest).ok()?).ok()?;
    let bytes = fs::read(data).ok()?;
    (found.key == *key && found.bytes == bytes.len() as u64).then_some(bytes)
}

fn store(
    root: &Path,
    data: &Path,
    manifest: &Path,
    key: &CacheKey,
    bytes: &[u8],
) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let _ = fs::remove_file(manifest); // no manifest = no valid entry while writing
    fs::write(data, bytes)?;
    let text = ron::to_string(&Manifest {
        key: key.clone(),
        bytes: bytes.len() as u64,
    })
    .map_err(io::Error::other)?;
    let partial = manifest.with_extension("ron.partial");
    fs::write(&partial, text)?;
    fs::rename(partial, manifest)
}

/// Studio cubemap: dark room, bright panels, warm floor. Metals need edges to reflect.
pub fn studio_cubemap() -> Image {
    let key = CacheKey {
        generator: GENERATOR_VERSION,
        name: "studio".into(),
        size: FACE,
        seed: 0,
    };
    let bytes = match cache_root() {
        Some(root) => load_or_generate(&root, &key, studio_pixels),
        None => studio_pixels(),
    };
    let mut image = Image::new(
        Extent3d {
            width: FACE,
            height: FACE,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}

fn studio_pixels() -> Vec<u8> {
    let mut out = Vec::with_capacity((FACE * FACE * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..FACE {
            for x in 0..FACE {
                let (u, v) = (
                    (x as f32 + 0.5) / FACE as f32 * 2.0 - 1.0,
                    (y as f32 + 0.5) / FACE as f32 * 2.0 - 1.0,
                );
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let mut rgb = if d.y < 0.0 {
                    Vec3::new(0.12, 0.09, 0.07)
                } else {
                    Vec3::new(0.18, 0.22, 0.30)
                };
                let panel = ops::atan2(d.x, d.z).rem_euclid(1.6) < 0.5 && (0.2..0.7).contains(&d.y);
                if panel {
                    rgb = Vec3::splat(4.0);
                }
                for channel in [rgb.x, rgb.y, rgb.z, 1.0] {
                    out.extend_from_slice(&half::f16::from_f32(channel).to_le_bytes());
                }
            }
        }
    }
    out
}
```

## 6. Entry point

```rust
fn main() {
    App::new().add_plugins((DefaultPlugins, sim::SimPlugin, view::ViewPlugin)).run();
}

fn load_crate(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset("crate.glb"))));
}
```

## 7. Headless tests

These run with no window and no GPU. Replace `game` with the crate name.

```rust
use std::time::Duration;

use bevy::{prelude::*, time::TimeUpdateStrategy};
use game::{
    cache::{CacheKey, load_or_generate},
    sim::{Crate, SimPlugin},
};

fn run(frame_hz: f64, seconds: f64) -> Vec3 {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        SimPlugin,
    ));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / frame_hz,
    )));
    app.finish();
    app.cleanup();
    for _ in 0..(seconds * frame_hz).round() as u32 + 1 {
        app.update();
    }
    let mut query = app
        .world_mut()
        .query_filtered::<&avian3d::prelude::Position, With<Crate>>();
    query.single(app.world()).unwrap().0
}

#[test]
fn simulation_does_not_depend_on_the_frame_rate() {
    let (slow, fast) = (run(30.0, 3.0), run(240.0, 3.0));
    assert!(
        slow.distance(fast) < 0.02,
        "30 fps {slow} vs 240 fps {fast}"
    );
    assert!(
        (slow.y - 0.5).abs() < 0.05,
        "the crate should rest on the floor: {slow}"
    );
}

#[test]
fn cache_regenerates_on_a_new_version_and_on_damage() {
    let root = std::env::temp_dir().join(format!("cache-test-{}", std::process::id()));
    let mut key = CacheKey {
        generator: 1,
        name: "noise".into(),
        size: 4,
        seed: 7,
    };
    assert_eq!(load_or_generate(&root, &key, || vec![1; 16]), vec![1; 16]);
    assert_eq!(
        load_or_generate(&root, &key, || panic!("must hit the cache")),
        vec![1; 16]
    );
    key.generator = 2;
    assert_eq!(load_or_generate(&root, &key, || vec![2; 16]), vec![2; 16]);
    std::fs::write(root.join("noise.bin"), [2; 3]).unwrap();
    assert_eq!(load_or_generate(&root, &key, || vec![3; 16]), vec![3; 16]);
    std::fs::remove_dir_all(&root).unwrap();
}
```

## 8. GLB check for Bevy

Run it in the asset step or in CI. It needs only Node.js.

```js
// usage: node check-glb.mjs assets/*.glb
import { readFileSync } from 'node:fs';

const UNSUPPORTED = new Set([
  'EXT_meshopt_compression', 'KHR_meshopt_compression', 'KHR_mesh_quantization',
  'KHR_draco_mesh_compression', 'EXT_texture_webp', 'KHR_texture_basisu',
]);
const files = process.argv.slice(2);
if (files.length === 0) throw new Error('no GLB files given');
let failed = false;
for (const file of files) {
  const data = readFileSync(file);
  if (data.toString('latin1', 0, 4) !== 'glTF') throw new Error(`${file}: not a GLB`);
  const gltf = JSON.parse(data.toString('utf8', 20, 20 + data.readUInt32LE(12)));
  const bad = (gltf.extensionsUsed ?? []).filter((name) => UNSUPPORTED.has(name));
  if (bad.length > 0) {
    failed = true;
    console.error(`${file}: Bevy cannot read ${bad.join(', ')}`);
  }
}
process.exit(failed ? 1 : 0);
```
