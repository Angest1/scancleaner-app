# Web Game Snippets

Reference code for `web-game-dev`. It passed `tsc --strict` and ran in a browser with `three` 0.187.0, `postprocessing` 6.39.6, `n8ao` 2.1.2, `@dimforge/rapier3d-compat` 0.21.0 and `@gltf-transform/cli` 4.5.1. `postprocessing` 6.39.6 accepts `three` from 0.168 up to, but not including, 0.188: check the range again before raising either one.

Values such as light intensity, occlusion radius or shadow extent are starting points for a scene in metres. The rules that must hold are in `SKILL.md`.

## Contents

1. Renderer, composer and quality tiers
2. Environment, sun and light-ratio probe
3. Fixed clock
4. Rapier with interpolation
5. Loading, instancing and disposal
6. Frame loop
7. Blender generator script

## 1. Renderer, composer and quality tiers

Exposure lives in `renderer.toneMappingExposure` and nowhere else. The curve is the `ToneMappingEffect`.

```ts
import { N8AOPostPass } from "n8ao";
import {
  BloomEffect, EffectComposer, EffectPass, RenderPass, SMAAEffect, ToneMappingEffect, ToneMappingMode,
} from "postprocessing";
import {
  HalfFloatType, NoToneMapping, PCFShadowMap, WebGLRenderer, type PerspectiveCamera, type Scene,
} from "three";

export type Tier = "low" | "medium" | "high";

export function createRenderer(canvas: HTMLCanvasElement): WebGLRenderer {
  const renderer = new WebGLRenderer({ canvas, antialias: false, powerPreference: "high-performance" });
  renderer.toneMapping = NoToneMapping; // the composer owns the curve
  renderer.toneMappingExposure = 1; // the only exposure in the project
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = PCFShadowMap;
  return renderer;
}

export function createComposer(renderer: WebGLRenderer, scene: Scene, camera: PerspectiveCamera, tier: Tier) {
  const composer = new EffectComposer(renderer, { frameBufferType: HalfFloatType });
  composer.addPass(new RenderPass(scene, camera));
  if (tier !== "low") {
    const ao = new N8AOPostPass(scene, camera);
    ao.setQualityMode(tier === "high" ? "Medium" : "Low");
    ao.configuration.aoRadius = 0.8; // metres: contact, not a dark halo
    ao.configuration.distanceFalloff = 1;
    ao.configuration.intensity = 2.5;
    ao.configuration.halfRes = true;
    composer.addPass(ao);
  }
  const bloom = new BloomEffect({ mipmapBlur: true, luminanceThreshold: 1, intensity: 0.5 });
  const toneMapping = new ToneMappingEffect({ mode: ToneMappingMode.AGX });
  composer.addPass(new EffectPass(camera, bloom, toneMapping)); // tone mapping last, once
  composer.addPass(new EffectPass(camera, new SMAAEffect()));
  return composer;
}
```

`n8ao` ships no type definitions. Declare what you use:

```ts
declare module "n8ao" {
  import type { Pass } from "postprocessing";
  import type { Camera, Color, Scene } from "three";
  export class N8AOPostPass extends Pass {
    constructor(scene: Scene, camera: Camera, width?: number, height?: number);
    configuration: {
      aoRadius: number;
      distanceFalloff: number;
      intensity: number;
      color: Color;
      halfRes: boolean;
      depthAwareUpsampling: boolean;
      screenSpaceRadius: boolean;
    };
    setQualityMode(mode: "Performance" | "Low" | "Medium" | "High" | "Ultra"): void;
  }
}
```

## 2. Environment, sun and light-ratio probe

`measureKeyFill` renders a grey card with the scene's own environment and lights, first without the sun and then with it. In the test scene, a room environment at intensity 0.2 with a sun of 4 measured 3.7. Raising the environment to 0.5 dropped it to 2.1, and so did adding one `HemisphereLight` of 1.5 instead. Both looked flat. The probe ignores point and spot lights, because their effect depends on position.

```ts
import {
  DirectionalLight, FloatType, HalfFloatType, Light, Mesh, MeshStandardMaterial, NoToneMapping, OrthographicCamera,
  PlaneGeometry, PMREMGenerator, Scene, Vector3, WebGLRenderTarget, type Texture, type WebGLRenderer,
} from "three";
import { HDRLoader } from "three/addons/loaders/HDRLoader.js";

/** Real HDRI as the only fill: no HemisphereLight, no AmbientLight. */
export async function loadEnvironment(renderer: WebGLRenderer, scene: Scene, url: string): Promise<() => void> {
  const source: Texture = await new HDRLoader().setDataType(HalfFloatType).loadAsync(url);
  const pmrem = new PMREMGenerator(renderer);
  const target = pmrem.fromEquirectangular(source);
  source.dispose();
  pmrem.dispose();
  scene.environment = target.texture;
  return () => {
    if (scene.environment === target.texture) scene.environment = null;
    target.dispose();
  };
}

/** Sun whose shadow box follows the player and moves in whole texels, so edges do not crawl. */
export function createSun(halfExtent = 30, mapSize = 2048) {
  const sun = new DirectionalLight(0xfff1dc, 4);
  sun.castShadow = true;
  sun.shadow.mapSize.set(mapSize, mapSize);
  const box = sun.shadow.camera;
  box.left = box.bottom = -halfExtent;
  box.right = box.top = halfExtent;
  box.near = 1;
  box.far = 160;
  sun.shadow.bias = -0.0004;
  sun.shadow.normalBias = 0.04;
  const offset = new Vector3(40, 60, 25);
  const local = new Vector3();
  const follow = (focus: Vector3) => {
    const texel = (2 * halfExtent) / mapSize;
    sun.position.copy(offset);
    sun.target.position.set(0, 0, 0);
    sun.updateMatrixWorld();
    sun.target.updateMatrixWorld();
    sun.shadow.updateMatrices(sun);
    local.copy(focus).applyMatrix4(box.matrixWorldInverse);
    local.x = Math.round(local.x / texel) * texel;
    local.y = Math.round(local.y / texel) * texel;
    local.applyMatrix4(box.matrixWorld);
    sun.target.position.copy(local);
    sun.position.copy(local).add(offset);
  };
  return { sun, follow };
}

/**
 * Lit-to-shadow ratio of a horizontal grey card under the scene's own lights
 * and environment. 1 = completely flat. Measure it per biome and time of day.
 */
export function measureKeyFill(renderer: WebGLRenderer, scene: Scene, key: DirectionalLight): number {
  const probe = new Scene();
  probe.environment = scene.environment;
  probe.environmentIntensity = scene.environmentIntensity;
  probe.environmentRotation.copy(scene.environmentRotation);
  const card = new Mesh(new PlaneGeometry(1, 1), new MeshStandardMaterial({ color: 0x808080, roughness: 1 }));
  card.rotation.x = -Math.PI / 2;
  probe.add(card);
  const fills: Light[] = [];
  scene.updateMatrixWorld();
  scene.traverseVisible((object) => {
    const light = object as Light;
    if (!light.isLight || light === key) return;
    const type = light.type;
    if (type === "HemisphereLight" || type === "AmbientLight" || type === "DirectionalLight") {
      const copy = light.clone() as Light;
      copy.castShadow = false;
      if (type === "DirectionalLight") aim(copy as DirectionalLight, light as DirectionalLight);
      fills.push(copy);
    }
  });
  for (const light of fills) probe.add(light);
  const sun = key.clone();
  sun.castShadow = false;
  aim(sun, key);

  const camera = new OrthographicCamera(-0.1, 0.1, 0.1, -0.1, 0.1, 10);
  camera.position.y = 2;
  camera.lookAt(0, 0, 0);
  const target = new WebGLRenderTarget(1, 1, { type: FloatType });
  const pixel = new Float32Array(4);
  const saved = { target: renderer.getRenderTarget(), toneMapping: renderer.toneMapping };
  renderer.toneMapping = NoToneMapping;
  const read = () => {
    renderer.setRenderTarget(target);
    renderer.render(probe, camera);
    renderer.readRenderTargetPixels(target, 0, 0, 1, 1, pixel);
    return 0.2126 * pixel[0]! + 0.7152 * pixel[1]! + 0.0722 * pixel[2]!;
  };
  const shadow = read();
  probe.add(sun);
  const lit = read();
  renderer.setRenderTarget(saved.target);
  renderer.toneMapping = saved.toneMapping;
  target.dispose();
  card.geometry.dispose();
  card.material.dispose();
  return lit / shadow;

  function aim(copy: DirectionalLight, from: DirectionalLight) {
    const a = from.getWorldPosition(new Vector3());
    const b = from.target.getWorldPosition(new Vector3());
    copy.position.copy(a.sub(b));
    copy.target.position.set(0, 0, 0);
  }
}
```

## 3. Fixed clock

```ts
/** One fixed clock for all gameplay: physics, enemies, projectiles and vehicles. */
export class FixedClock {
  private accumulator = 0;
  constructor(readonly step = 1 / 60, private readonly maxSteps = 5) {}

  /** Runs whole steps and returns the 0..1 blend for rendering between the last two. */
  advance(frameSeconds: number, simulate: (dt: number) => void): number {
    this.accumulator += Math.max(0, frameSeconds);
    let steps = 0;
    while (this.accumulator >= this.step && steps < this.maxSteps) {
      simulate(this.step);
      this.accumulator -= this.step;
      steps += 1;
    }
    if (steps === this.maxSteps) this.accumulator %= this.step; // drop debt after a stall
    return this.accumulator / this.step;
  }
}
```

## 4. Rapier with interpolation

Use it only when the game needs rigid bodies. A character controller over a height field does not.

```ts
import RAPIER from "@dimforge/rapier3d-compat";
import { Quaternion, Vector3, type Object3D } from "three";

interface Tracked { body: RAPIER.RigidBody; view: Object3D; p0: Vector3; p1: Vector3; q0: Quaternion; q1: Quaternion }

export async function createPhysics(step: number) {
  await RAPIER.init();
  const world = new RAPIER.World({ x: 0, y: -9.81, z: 0 });
  world.timestep = step;
  const tracked = new Set<Tracked>();
  return {
    world,
    track(body: RAPIER.RigidBody, view: Object3D) {
      const p = new Vector3().copy(body.translation());
      const q = new Quaternion().copy(body.rotation());
      const item: Tracked = { body, view, p0: p.clone(), p1: p, q0: q.clone(), q1: q };
      tracked.add(item);
      return () => {
        tracked.delete(item);
        world.removeRigidBody(body);
      };
    },
    step() {
      world.step();
      for (const t of tracked) {
        t.p0.copy(t.p1);
        t.q0.copy(t.q1);
        t.p1.copy(t.body.translation());
        t.q1.copy(t.body.rotation());
      }
    },
    present(alpha: number) {
      for (const t of tracked) {
        t.view.position.lerpVectors(t.p0, t.p1, alpha);
        t.view.quaternion.slerpQuaternions(t.q0, t.q1, alpha);
      }
    },
    dispose: () => world.free(), // WASM memory: the garbage collector never frees it
  };
}
```

## 5. Loading, instancing and disposal

Pass shared resources (atlases, kit geometry) in `keep`, so releasing one world does not break the next.

```ts
import { InstancedMesh, Material, Mesh, Texture, type Matrix4, type Object3D } from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { MeshoptDecoder } from "three/addons/libs/meshopt_decoder.module.js";

export const gltfLoader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder);

/** One draw call per mesh of the piece, however many copies are placed. */
export function instancePiece(piece: Object3D, placements: readonly Matrix4[]): InstancedMesh[] {
  piece.updateMatrixWorld(true);
  const result: InstancedMesh[] = [];
  piece.traverse((object) => {
    const mesh = object as Mesh;
    if (!mesh.isMesh) return;
    const instances = new InstancedMesh(mesh.geometry, mesh.material, placements.length);
    const local = mesh.matrixWorld.clone();
    placements.forEach((placement, i) => instances.setMatrixAt(i, placement.clone().multiply(local)));
    instances.castShadow = instances.receiveShadow = true;
    instances.computeBoundingSphere();
    result.push(instances);
  });
  return result;
}

/** Frees geometry, materials AND their textures. `material.dispose()` leaves the textures alive. */
export function disposeTree(root: Object3D, keep: ReadonlySet<unknown> = new Set()): void {
  const seen = new Set<unknown>(keep);
  const once = (item: { dispose(): void } | null | undefined) => {
    if (!item || seen.has(item)) return;
    seen.add(item);
    item.dispose();
  };
  root.traverse((object) => {
    const mesh = object as Mesh;
    if (!mesh.isMesh) return;
    once(mesh.geometry);
    if ((mesh as unknown as InstancedMesh).isInstancedMesh) (mesh as unknown as InstancedMesh).dispose();
    for (const material of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
      if (seen.has(material)) continue;
      for (const value of Object.values(material as Material)) if (value instanceof Texture) once(value);
      once(material);
    }
  });
  root.removeFromParent();
}
```

## 6. Frame loop

```ts
const clock = new FixedClock();
const timer = new Timer();
timer.connect(document); // time spent in a hidden tab is not one huge frame

renderer.setAnimationLoop((now) => {
  timer.update(now);
  const alpha = clock.advance(timer.getDelta(), (dt) => {
    game.update(dt); // enemies, projectiles, vehicles: the same clock for all
    physics.step();
  });
  physics.present(alpha);
  follow(player.position); // sun and shadow box
  composer.render();
});
```

## 7. Blender generator script

```python
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import blender_polish as bp

bp.reset_scene()
wood = bp.make_pbr_material(
    "Wood", (1, 1, 1),
    base_image=bp.make_base_image("WoodBase", (0.36, 0.20, 0.10), (0.52, 0.33, 0.16)),
    orm_image=bp.make_orm_image("WoodOrm", (0.45, 0.85)),
)
bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, 0.5))
crate = bpy.context.object
crate.name = "Crate"
crate.scale = (1.2, 0.8, 1.0)  # metres; the finish applies it
crate.data.materials.append(wood)

print(bp.finish_scene(bevel_width=0.02))
bp.export_glb("raw/crate.glb")
```

Procedural shader nodes do not survive the glTF export. Use image textures, or bake the nodes to an image first.
