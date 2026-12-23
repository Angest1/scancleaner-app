# Godot 4.8 Reference

Detail for the `GAM-03` controls of `desktop-game-dev`. Characters seen from near (fur, eyes, growth stages, procedural motion) are in [godot-characters.md](godot-characters.md). **Preventive baseline**: no shipped Godot game was audited. The rules carry over failures measured in the web and Bevy work, plus traps reproduced in the engine.

All code below ran on the official Godot 4.8 Standard build (Windows, Forward+, Radeon RX 5500 XT). Statements marked *docs* come from the 4.8 source or class reference and were not reproduced. `LightmapGI` baking and the Mobile renderer were not run.

## Contents

1. Renderer support
2. Project settings
3. Light, colour and quality tiers
4. Choosing global illumination
5. GLB route from Blender
6. Photo scans
7. Physics and collisions
8. Hordes: MultiMesh with baked animation
9. Animation
10. Trails
11. Textures and disk use
12. Command-line gate
13. Tests
14. Checklist

## 1. Renderer support

Choose the renderer first. An effect set on the wrong renderer is ignored, so a scene tuned in one looks flat in another (*docs*).

| Feature | Forward+ | Mobile |
|---|---|---|
| Screen-space contact shadows, multi-bounce occlusion | yes | no |
| SSAO | yes | no (Compatibility has it) |
| SSIL, SSR, SDFGI, volumetric fog | yes | no |
| Soft shadows from `light_angular_distance` on the sun | yes | no |
| Soft shadows from `light_size` on lamps | yes | yes |
| `LightmapGI`, reflection probes, AgX | yes | yes |

On Mobile, contact comes from baked lightmaps, occlusion textures and soft blob decals under moving objects.

Contact shadows work only for a `DirectionalLight3D` with shadows enabled, and only from casters visible on screen. A lamp in an interior never gets them: use its shadow map with a small bias, SSAO and baked occlusion.

## 2. Project settings

`3d/physics_engine` must be written out. Left unset, it reports `DEFAULT`, which is not Jolt in an upgraded project. Contact shadows, multi-bounce occlusion and texture streaming are off by default.

```ini
config_version=5

[application]

config/name="Game"
config/features=PackedStringArray("4.8", "Forward Plus")

[debug]

gdscript/warnings/untyped_declaration=2
gdscript/warnings/unsafe_method_access=1
gdscript/warnings/unsafe_property_access=1

[editor_plugins]

enabled=PackedStringArray("res://addons/gltf_clearcoat/plugin.cfg")

[physics]

3d/physics_engine="Jolt Physics"
common/physics_ticks_per_second=60
common/physics_interpolation=true

[rendering]

renderer/rendering_method="forward_plus"
lights_and_shadows/contact_shadow/enabled=true
lights_and_shadows/multi_bounce_occlusion/enabled=true
anti_aliasing/quality/use_taa=true
textures/streaming/enabled=true
textures/streaming/memory_budget_enabled=true
textures/streaming/memory_budget_mb=1024
```

Use the Standard build. Choose .NET only when the project has a recorded need for C#, and GDExtension only for a measured CPU cost. `untyped_declaration=2` turns untyped code into an error, so strict typing does not depend on review.

## 3. Light, colour and quality tiers

One node owns the sun, sky, exposure and tiers. `src/stage.gd`:

```gdscript
class_name Stage
extends Node3D
## One sun, one HDR sky and one place that owns exposure and quality.

enum Quality { LOW, HIGH, ULTRA }

@export var sky_panorama: Texture2D
@export var quality: Quality = Quality.HIGH
@export var interior: bool = false

var sun: DirectionalLight3D = DirectionalLight3D.new()
var environment: Environment = Environment.new()
var camera_attributes: CameraAttributesPractical = CameraAttributesPractical.new()


func _ready() -> void:
	var sky_material: PanoramaSkyMaterial = PanoramaSkyMaterial.new()
	sky_material.panorama = sky_panorama
	var sky: Sky = Sky.new()
	sky.sky_material = sky_material
	environment.sky = sky
	environment.background_mode = Environment.BG_SKY
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_SKY # never a flat colour
	environment.ambient_light_sky_contribution = 1.0
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	environment.background_energy_multiplier = 1.0 # the fill: set it with light_probe.gd

	environment.tonemap_mode = Environment.TONE_MAPPER_AGX
	environment.tonemap_exposure = 1.0 # the only exposure control
	environment.glow_enabled = true
	environment.glow_hdr_threshold = 1.05

	sun.rotation_degrees = Vector3(-50.0, -35.0, 0.0)
	sun.light_energy = 3.0
	sun.light_angular_distance = 0.5 # degrees, like the real sun
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 40.0 # fit it to the playable view

	camera_attributes.dof_blur_far_enabled = true
	camera_attributes.dof_blur_far_distance = 18.0
	camera_attributes.dof_blur_far_transition = 12.0
	camera_attributes.dof_blur_amount = 0.04

	var world: WorldEnvironment = WorldEnvironment.new()
	world.environment = environment
	world.camera_attributes = camera_attributes
	add_child(world)
	add_child(sun)
	apply_quality(quality)


func apply_quality(level: Quality) -> void:
	quality = level
	environment.ssao_enabled = level >= Quality.HIGH
	environment.ssao_radius = 0.6
	environment.ssao_intensity = 2.0
	environment.ssil_enabled = level == Quality.ULTRA
	environment.sdfgi_enabled = interior and level == Quality.ULTRA # off where LightmapGI is baked
	sun.shadow_contact_shadows_allow = level >= Quality.HIGH
	camera_attributes.dof_blur_far_enabled = level == Quality.ULTRA
	RenderingServer.directional_shadow_atlas_set_size(2048 if level == Quality.LOW else 4096, true)
```

The sky needs a horizon and bright panels, because clearcoat and metal show only what the sky contains. Use a licensed HDRI, or generate a studio sky. `tools/make_studio_sky.gd`, run with `godot --headless --path . --script res://tools/make_studio_sky.gd`:

```gdscript
extends SceneTree
## Writes an HDR panorama with a horizon and three bright panels.
## A smooth gradient gives reflections nothing to show.

const SIZE: Vector2i = Vector2i(1024, 512)


func _init() -> void:
	var image: Image = Image.create_empty(SIZE.x, SIZE.y, false, Image.FORMAT_RGBF)
	for y: int in SIZE.y:
		var up: float = 1.0 - 2.0 * (y + 0.5) / SIZE.y
		for x: int in SIZE.x:
			var turn: float = (x + 0.5) / SIZE.x
			var sky: Color = Color(0.55, 0.7, 1.0) * lerpf(0.9, 0.35, clampf(up, 0.0, 1.0))
			var ground: Color = Color(0.16, 0.13, 0.11)
			var color: Color = ground.lerp(sky, smoothstep(-0.03, 0.03, up))
			color += Color(1.0, 0.92, 0.8) * 6.0 * _panel(turn, up, 0.18, 0.45, 0.05, 0.22)
			color += Color(0.8, 0.9, 1.0) * 3.0 * _panel(turn, up, 0.55, 0.35, 0.09, 0.12)
			color += Color(1.0, 0.95, 0.9) * 4.0 * _panel(turn, up, 0.83, 0.6, 0.03, 0.25)
			image.set_pixel(x, y, color)
	quit(0 if image.save_exr("res://assets/studio_sky.exr") == OK else 1)


func _panel(turn: float, up: float, at: float, height: float, half_width: float, half_height: float) -> float:
	var edge_x: float = 1.0 - smoothstep(half_width * 0.85, half_width, absf(turn - at))
	var edge_y: float = 1.0 - smoothstep(half_height * 0.9, half_height, absf(up - height))
	return edge_x * edge_y
```

Measure the light ratio before adding art. `tools/light_probe.gd`:

```gdscript
extends SceneTree
## Measures how much brighter a grey card is in the sun than in shadow.
## Needs a window and a GPU: godot --path . --script res://tools/light_probe.gd

const MINIMUM_RATIO: float = 3.0


func _initialize() -> void:
	_measure.call_deferred()


func _measure() -> void:
	var stage: Stage = Stage.new()
	stage.sky_panorama = load("res://assets/studio_sky.exr")
	root.add_child(stage)
	stage.environment.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	stage.environment.tonemap_exposure = 0.25 # keeps the card below white
	stage.environment.glow_enabled = false
	stage.camera_attributes.dof_blur_far_enabled = false
	var card: MeshInstance3D = MeshInstance3D.new()
	var plane: PlaneMesh = PlaneMesh.new()
	plane.size = Vector2(4.0, 4.0)
	var grey: StandardMaterial3D = StandardMaterial3D.new()
	grey.albedo_color = Color(0.5, 0.5, 0.5)
	grey.roughness = 1.0
	grey.metallic_specular = 0.0
	plane.material = grey
	card.mesh = plane
	stage.add_child(card)
	var camera: Camera3D = Camera3D.new()
	camera.position = Vector3(0.0, 2.0, 0.0)
	camera.rotation_degrees = Vector3(-90.0, 0.0, 0.0)
	stage.add_child(camera)
	camera.make_current()
	var lit: float = await _card_value()
	stage.sun.visible = false
	var shade: float = await _card_value()
	var ratio: float = lit / maxf(shade, 0.0001)
	print("light_probe: lit %.3f shade %.3f ratio %.2f" % [lit, shade, ratio])
	quit(0 if ratio >= MINIMUM_RATIO and lit < 0.95 else 1)


func _card_value() -> float:
	for frame: int in 40: # sky radiance and TAA need time to settle
		await process_frame
	await RenderingServer.frame_post_draw
	var image: Image = root.get_texture().get_image()
	return image.get_pixel(image.get_width() / 2, image.get_height() / 2).srgb_to_linear().g
```

Measured with this sky: sun 2.0 and sky 0.35 gave 14.7 (shadows too black), sun 2.0 and sky 1.0 gave 2.7 (flat), sun 3.0 and sky 1.0 gave 3.6. Change the two energies, never the exposure, until the ratio is right.

## 4. Choosing global illumination

Use one source of diffuse indirect light per scene. Two add up and wash out the shadows.

| Scene | Use | Notes |
|---|---|---|
| Prototype, open exterior | SDFGI | Forward+ only. Thin walls leak light |
| Static interior | `LightmapGI` | baked in the editor. Needs UV2: set `meshes/light_baking` to Static Lightmaps in the import options. Turn SDFGI off |
| Level generated at run time | SDFGI or `VoxelGI` | `LightmapGI` cannot be baked in an exported game |
| Mobile | `LightmapGI` and probes | no screen-space help |

`LightmapGI` ignores CSG and primitive meshes (*docs*). The import option was tested: it creates UV2 on the meshes from `blender_polish.py`. Keep the `.unwrap_cache` files in version control so UVs stay stable.

## 5. GLB route from Blender

`blender_polish.py` needs no change for Godot. Scale (1 unit = 1 m), `Y` up, base colour, ORM and occlusion arrive correctly.

| In the GLB | Result in Godot 4.8 |
|---|---|
| `KHR_materials_clearcoat` | **dropped without a message**; restored by the plugin below |
| `EXT_meshopt_compression`, `KHR_mesh_quantization`, Draco | the file does not load |
| WebP and KTX2 textures, `KHR_texture_transform`, `KHR_materials_unlit`, emissive strength | supported (*docs*) |

So a web build of an asset is a separate output here too. `export_glb` writes static meshes only. An animated character needs its own `bpy.ops.export_scene.gltf` call with `export_animations=True`.

glTF models face `+Z`, and `look_at` points `-Z` by default. Pass `use_model_front = true`, or every character walks backwards.

`addons/gltf_clearcoat/plugin.cfg`:

```ini
[plugin]

name="glTF Clearcoat"
description="Keeps KHR_materials_clearcoat when a GLB is imported."
author="Project"
version="1.0"
script="plugin.gd"
```

`addons/gltf_clearcoat/plugin.gd`:

```gdscript
@tool
extends EditorPlugin

const ClearcoatExtension: GDScript = preload("clearcoat_extension.gd")
var _extension: GLTFDocumentExtension


func _enter_tree() -> void:
	_extension = ClearcoatExtension.new()
	GLTFDocument.register_gltf_document_extension(_extension)


func _exit_tree() -> void:
	GLTFDocument.unregister_gltf_document_extension(_extension)
```

`addons/gltf_clearcoat/clearcoat_extension.gd`:

```gdscript
@tool
extends GLTFDocumentExtension
## Godot 4.8 drops KHR_materials_clearcoat without a message. This puts it back.

const NAME: String = "KHR_materials_clearcoat"


func _get_supported_extensions() -> PackedStringArray:
	return PackedStringArray([NAME])


func _import_preflight(_state: GLTFState, extensions: PackedStringArray) -> Error:
	return OK if extensions.has(NAME) else ERR_SKIP


func _import_pre_generate(state: GLTFState) -> Error:
	var sources: Array = state.json.get("materials", [])
	var materials: Array[Material] = state.get_materials()
	for index: int in mini(sources.size(), materials.size()):
		var source: Dictionary = sources[index]
		var extensions: Dictionary = source.get("extensions", {})
		var material: BaseMaterial3D = materials[index] as BaseMaterial3D
		if material == null or not extensions.has(NAME):
			continue
		var coat: Dictionary = extensions[NAME]
		material.clearcoat_enabled = true
		material.clearcoat = coat.get("clearcoatFactor", 0.0)
		material.clearcoat_roughness = coat.get("clearcoatRoughnessFactor", 0.0)
		if coat.has("clearcoatTexture") or coat.has("clearcoatRoughnessTexture"):
			push_warning("%s: clearcoat textures are not converted" % material.resource_name)
	return OK
```

A GLB imported before the plugin existed keeps the wrong material. Reimport it.

Images inside a GLB are extracted beside it by default. If the project also has them as separate files for a custom shader, every texture is stored twice. Set `gltf/embedded_image_handling=0` in the `.import` file, delete the extracted copies and reimport.

Godot imports every image and model below the project folder. Put an empty `.gdignore` in folders with concept art, review renders and Blender sources.

Material contrast, for the same light: varnish, ceramic and eyes use `clearcoat` 1.0 with `clearcoat_roughness` 0.03 to 0.1; cloth and raw wood stay at roughness 0.8 to 0.95 with a roughness texture; metal uses `metallic` 1.0.

## 6. Photo scans

Many scans arrive unlit, or with the photo in the emission channel. They glow and ignore every light. Set this script as the import script of the scan. `src/scan_import.gd`:

```gdscript
@tool
extends EditorScenePostImport
## Import script for photo scans. Many scans arrive unlit or with the photo in the
## emission channel, so they glow and ignore every light in the scene.


func _post_import(scene: Node) -> Object:
	for node: Node in scene.find_children("*", "MeshInstance3D", true, false):
		var mesh: Mesh = (node as MeshInstance3D).mesh
		for surface: int in mesh.get_surface_count():
			var material: BaseMaterial3D = mesh.surface_get_material(surface) as BaseMaterial3D
			if material != null:
				_light(material)
	return scene


func _light(material: BaseMaterial3D) -> void:
	var was_unlit: bool = material.shading_mode == BaseMaterial3D.SHADING_MODE_UNSHADED
	var photo: Texture2D = material.get_texture(BaseMaterial3D.TEXTURE_EMISSION)
	var photo_in_emission: bool = photo != null and material.albedo_texture == null
	if photo_in_emission:
		material.albedo_texture = photo
		material.albedo_color = Color.WHITE
		material.emission_enabled = false
		material.set_texture(BaseMaterial3D.TEXTURE_EMISSION, null)
	if was_unlit or photo_in_emission:
		material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
		material.metallic = 0.0
		material.roughness = 0.9
```

Reduce the scan in Blender, bake the detail to a normal map, and remove strong baked shadows from the photo, or the object carries two sets of shadows. Record the licence of each scan.

## 7. Physics and collisions

- Movement, damage and timers run in `_physics_process`. With `physics_interpolation` on, call `reset_physics_interpolation()` after a teleport.
- Build collision for complex or scanned models by hand from boxes, capsules and a few convex hulls, in an inherited scene. An automatic trimesh on a dense mesh is slow and has no inside.
- The `*_into` queries of 4.8 reuse one result object. 20,000 rays took 20 ms this way and 74 ms with new objects each time.

`src/ground_probe.gd`:

```gdscript
class_name GroundProbe
extends RefCounted
## Physics rays without an allocation per call: query and result are reused.

var _query: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.new()
var _result: PhysicsIntersectRayResult3D = PhysicsIntersectRayResult3D.new()


func _init(mask: int, exclude: Array[RID] = []) -> void:
	_query.collision_mask = mask
	_query.exclude = exclude


## Call it from _physics_process. Returns the ground height, or NAN with no hit.
func height(space: PhysicsDirectSpaceState3D, from: Vector3, depth: float) -> float:
	_query.from = from
	_query.to = from + Vector3.DOWN * depth
	# On a miss the result keeps its old values, so only the return value counts.
	return _result.get_position().y if space.intersect_ray_into(_query, _result) else NAN
```

## 8. Hordes: MultiMesh with baked animation

`MultiMesh` ignores skeletons and blend shapes. Bake the clip into textures (VAT) and play it in the vertex shader. `tools/bake_vat.gd`:

```gdscript
extends SceneTree
## Bakes one looping clip of a skinned GLB into a mesh and two textures.
## Needs a window: headless mode has no skeleton data.
## godot --path . --script res://tools/bake_vat.gd

const SOURCE: String = "res://assets/critter.glb"
const CLIP: StringName = &"walk"
const FRAMES: int = 24
const TARGET: String = "res://assets/critter_vat"


func _initialize() -> void:
	_bake.call_deferred()


func _bake() -> void:
	var model: Node3D = (load(SOURCE) as PackedScene).instantiate() as Node3D
	root.add_child(model)
	var player: AnimationPlayer = model.find_children("*", "AnimationPlayer", true, false)[0] as AnimationPlayer
	var skin: MeshInstance3D = model.find_children("*", "MeshInstance3D", true, false)[0] as MeshInstance3D
	var length: float = player.get_animation(CLIP).length
	player.play(CLIP)
	var mesh: ArrayMesh = null
	var positions: Image = null
	var normals: Image = null
	var motion: float = 0.0
	for frame: int in FRAMES: # the last frame equals the first, so it is left out
		player.seek(length * frame / FRAMES, true)
		await process_frame
		var pose: ArrayMesh = skin.bake_mesh_from_current_skeleton_pose()
		var arrays: Array = pose.surface_get_arrays(0)
		var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var directions: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
		if mesh == null:
			mesh = pose
			positions = Image.create_empty(points.size(), FRAMES, false, Image.FORMAT_RGBAH)
			normals = Image.create_empty(points.size(), FRAMES, false, Image.FORMAT_RGBAH)
		for index: int in points.size():
			var point: Vector3 = points[index]
			var direction: Vector3 = directions[index]
			var first: Color = positions.get_pixel(index, 0)
			if frame > 0:
				motion = maxf(motion, point.distance_to(Vector3(first.r, first.g, first.b)))
			positions.set_pixel(index, frame, Color(point.x, point.y, point.z))
			normals.set_pixel(index, frame, Color(direction.x, direction.y, direction.z))
	# Saved as resources: a texture import would compress them and break the pose.
	var failed: bool = ResourceSaver.save(mesh, TARGET + "_mesh.res") != OK
	failed = ResourceSaver.save(ImageTexture.create_from_image(positions), TARGET + "_position.res") != OK or failed
	failed = ResourceSaver.save(ImageTexture.create_from_image(normals), TARGET + "_normal.res") != OK or failed
	print("bake_vat: %d vertices, %d frames, largest motion %.3f m" % [positions.get_width(), FRAMES, motion])
	quit(1 if failed or motion < 0.001 else 0)
```

`src/horde/horde.gdshader`:

```glsl
shader_type spatial;

// Rows are frames, columns are vertices. INSTANCE_CUSTOM: x = gait phase, y = tint.
uniform sampler2D vat_position : filter_nearest, repeat_disable;
uniform sampler2D vat_normal : filter_nearest, repeat_disable;
uniform vec3 fur : source_color = vec3(0.60, 0.45, 0.33);

varying float tint;

void vertex() {
	int frames = textureSize(vat_position, 0).y;
	float cursor = fract(INSTANCE_CUSTOM.x) * float(frames);
	int now = int(cursor) % frames;
	int next = (now + 1) % frames;
	float blend = fract(cursor);
	VERTEX = mix(texelFetch(vat_position, ivec2(VERTEX_ID, now), 0).xyz,
			texelFetch(vat_position, ivec2(VERTEX_ID, next), 0).xyz, blend);
	NORMAL = normalize(mix(texelFetch(vat_normal, ivec2(VERTEX_ID, now), 0).xyz,
			texelFetch(vat_normal, ivec2(VERTEX_ID, next), 0).xyz, blend));
	tint = INSTANCE_CUSTOM.y;
}

void fragment() {
	ALBEDO = fur * mix(vec3(0.55, 0.6, 0.7), vec3(1.2, 1.05, 0.9), tint);
	ROUGHNESS = mix(0.78, 0.95, tint);
	SPECULAR = 0.3;
}
```

`src/horde/horde.gd`:

```gdscript
class_name Horde
extends MultiMeshInstance3D
## Hundreds of walkers in one draw call: no bodies, no nodes, no skeletons.

const FLOATS: int = 16 # a 3x4 transform and four custom values
const RADIUS: float = 0.14
const CELL: float = RADIUS * 2.0
const STRIDE: float = 0.16 # metres covered by one gait cycle

@export var count: int = 400
@export var arena: float = 10.0
@export var goal: Vector2 = Vector2.ZERO

var places: PackedVector2Array = []
var _speeds: PackedFloat32Array = []
var _phases: PackedFloat32Array = []
var _headings: PackedFloat32Array = []
var _current: PackedFloat32Array = []
var _previous: PackedFloat32Array = []
var _next: PackedInt32Array = []
var _cells: Dictionary[Vector2i, int] = {}


func setup(mesh: Mesh, shader_material: ShaderMaterial, seed_value: int) -> void:
	var random: RandomNumberGenerator = RandomNumberGenerator.new()
	random.seed = seed_value
	material_override = shader_material
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true # before instance_count, or it is ignored
	multimesh.mesh = mesh
	multimesh.instance_count = count
	# The shader moves the vertices, so the engine cannot know the real bounds.
	multimesh.custom_aabb = AABB(Vector3(-arena, -0.1, -arena), Vector3(arena * 2.0, 0.5, arena * 2.0))
	places.resize(count)
	_next.resize(count)
	_current.resize(count * FLOATS)
	for index: int in count:
		places[index] = Vector2(random.randf_range(-arena, arena), random.randf_range(-arena, arena))
		_speeds.append(random.randf_range(0.5, 1.1))
		_phases.append(random.randf())
		_headings.append(random.randf_range(-PI, PI))
		_current[index * FLOATS + 13] = random.randf() # tint, never changes
	step(0.0)


func _physics_process(delta: float) -> void:
	step(delta)


func step(delta: float) -> void:
	_rebuild_cells()
	_previous = _current.duplicate()
	for index: int in count:
		var place: Vector2 = places[index]
		var to_goal: Vector2 = goal - place
		var wish: Vector2 = to_goal.normalized() if to_goal.length() > 1.2 else Vector2.ZERO
		wish += _separation(index, place) * 2.5
		var velocity: Vector2 = wish.limit_length(1.0) * _speeds[index]
		var travel: float = velocity.length() * delta
		place = (place + velocity * delta).clampf(-arena, arena)
		places[index] = place
		if travel > 0.0005:
			_headings[index] = rotate_toward(_headings[index], atan2(velocity.x, velocity.y), 6.0 * delta)
		# Phase follows distance, so feet keep up with speed. Both ticks wrap together:
		# custom data is stored in half precision and is interpolated between ticks.
		var phase: float = fposmod(_phases[index] + travel / STRIDE, 1.0)
		_phases[index] = phase
		var at: int = index * FLOATS
		var sine: float = sin(_headings[index])
		var cosine: float = cos(_headings[index])
		_current[at] = cosine
		_current[at + 2] = sine
		_current[at + 3] = place.x
		_current[at + 5] = 1.0
		_current[at + 8] = -sine
		_current[at + 10] = cosine
		_current[at + 11] = place.y
		_current[at + 12] = phase
		_previous[at + 12] = phase - travel / STRIDE + 1.0
		_current[at + 12] += 1.0
	multimesh.set_buffer_interpolated(_current, _previous if delta > 0.0 else _current)


func neighbours(index: int, radius: float) -> PackedInt32Array:
	var found: PackedInt32Array = []
	var place: Vector2 = places[index]
	var reach: int = ceili(radius / CELL)
	var centre: Vector2i = Vector2i((place / CELL).floor())
	for x: int in range(centre.x - reach, centre.x + reach + 1):
		for y: int in range(centre.y - reach, centre.y + reach + 1):
			var other: int = _cells.get(Vector2i(x, y), -1)
			while other >= 0:
				if other != index and places[other].distance_to(place) < radius:
					found.append(other)
				other = _next[other]
	return found


func _rebuild_cells() -> void:
	_cells.clear()
	for index: int in count: # a linked list per cell: no array per cell
		var cell: Vector2i = Vector2i((places[index] / CELL).floor())
		_next[index] = _cells.get(cell, -1)
		_cells[cell] = index


func _separation(index: int, place: Vector2) -> Vector2:
	var push: Vector2 = Vector2.ZERO
	var centre: Vector2i = Vector2i((place / CELL).floor())
	for x: int in range(centre.x - 1, centre.x + 2):
		for y: int in range(centre.y - 1, centre.y + 2):
			var other: int = _cells.get(Vector2i(x, y), -1)
			while other >= 0:
				if other != index:
					var away: Vector2 = place - places[other]
					var gap: float = away.length()
					if gap < CELL and gap > 0.0001:
						push += away / gap * (1.0 - gap / CELL)
				other = _next[other]
	return push
```

Measured with 400 walkers at 1280 x 720: median frame 1.9 ms in LOW, 2.4 in HIGH and 3.7 in ULTRA, 24 draw calls, and 1.4 to 2.7 ms of GDScript per physics tick. A `MultiMesh` is culled as one object, so split a large map into sectors. Past about a thousand agents, measure the tick before adding more, and move `step` to GDExtension only if it is the real cost.

## 9. Animation

- `AnimationTree` blends the clips. Procedural layers are `SkeletonModifier3D` nodes under the skeleton, which run after it: `LookAtModifier3D` for head and ears, `TwoBoneIK3D` for feet, `SpringBoneSimulator3D` for tails.
- Makima interpolation smooths clips with few keys without the overshoot of cubic. A clip baked at every frame gains nothing. Export sparse keys from Blender, then set this import script. `src/makima_import.gd`:

```gdscript
@tool
extends EditorScenePostImport
## Set it as the import script of an animated GLB. It helps clips with few keys:
## clips baked at every frame have nothing left to interpolate.


func _post_import(scene: Node) -> Object:
	for node: Node in scene.find_children("*", "AnimationPlayer", true, false):
		var player: AnimationPlayer = node as AnimationPlayer
		for clip: StringName in player.get_animation_list():
			var animation: Animation = player.get_animation(clip)
			for track: int in animation.get_track_count():
				if not animation.track_is_compressed(track):
					animation.track_set_interpolation_type(track, Animation.INTERPOLATION_MAKIMA)
	return scene
```

- Idle, breathing and lean follow the same rules as the creature section of `web-game-dev`: phase from distance travelled, never from a shared clock.

## 10. Trails

`Trail3D` limits its colour to 1.0, so it never reaches a glow threshold above 1.0. Put the energy in a custom material: `material_mode = LineBase3D.MATERIAL_MODE_CUSTOM`. The material must also widen the ribbon itself, from the tangent and width in `CUSTOM0`. `src/fx/trail_glow.gdshader`:

```glsl
shader_type spatial;
render_mode blend_add, depth_draw_never, unshaded, cull_disabled, shadows_disabled;

// Trail3D clamps its own colour to 1.0, so the HDR energy lives here.
uniform vec3 tint : source_color = vec3(1.0, 0.75, 0.4);
uniform float energy = 4.0;

void vertex() {
	if (dot(CUSTOM0.xyz, CUSTOM0.xyz) > 0.0) { // tangent and width of the trail
		vec3 eye = (inverse(MODELVIEW_MATRIX) * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
		vec3 binormal = normalize(cross(VERTEX - eye, CUSTOM0.xyz));
		VERTEX += CUSTOM0.w * binormal;
	}
}

void fragment() {
	ALBEDO = tint * energy;
	ALPHA = COLOR.a * smoothstep(0.0, 0.35, UV.y) * smoothstep(1.0, 0.65, UV.y);
}
```

Always limit `lifetime` or length. Setting `emitting` to true again clears the trail that is still visible (*docs*).

## 11. Textures and disk use

- 3D textures use VRAM compression with mipmaps. VAT textures are the exception: saved as `.res`, because compression breaks the pose.
- Streaming needs mipmaps and a memory budget that matches the smallest supported card.
- `.godot/` is a cache: ignore it in version control. Commit `.import` and `.uid` files.
- A file named `_sc_` beside the editor executable keeps editor settings and export templates next to it, which saves space on the system disk. It does not move `user://`: logs, saves and the shader cache still go to the user profile.

## 12. Command-line gate

Three commands look like a gate and are not:

- `godot --headless --check-only` without `--script` checks nothing and ends with an error.
- `--check-only --script <file>` checks one file, and fails wrongly when that file uses an autoload.
- `--import` returns 0 even when a GLB fails to load.

The gate loads every script, scene, shader and model and fails on any logged error. It is a scene, because autoloads do not exist under `--script`. In a test it caught a type error, untyped code, a broken shader, an unreadable GLB and a missing script, with no false alarm on a project with autoloads.

`tools/check_project.tscn`:

```ini
[gd_scene format=3]

[ext_resource type="Script" path="res://tools/check_project.gd" id="1"]

[node name="CheckProject" type="Node"]
script = ExtResource("1")
```

`tools/check_project.gd`:

```gdscript
extends Node
## Loads every script, scene, shader and model, and fails on any logged error.
## Runs as a scene, because autoload names do not exist under --script:
## godot --headless --path . res://tools/check_project.tscn

const TYPES: PackedStringArray = ["gd", "tscn", "tres", "gdshader", "glb"]


class ErrorLog extends Logger:
	var messages: PackedStringArray = []
	var _lock: Mutex = Mutex.new()

	func _log_error(_function: String, file: String, line: int, code: String, rationale: String,
			_editor_notify: bool, error_type: int, _traces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_WARNING:
			return
		_lock.lock()
		messages.append("%s:%d %s %s" % [file, line, code, rationale])
		_lock.unlock()


func _ready() -> void:
	var log: ErrorLog = ErrorLog.new()
	OS.add_logger(log)
	var paths: PackedStringArray = _collect("res://")
	var failed: int = 0
	for path: String in paths:
		var before: int = log.messages.size()
		var resource: Resource = ResourceLoader.load(path, "", ResourceLoader.CACHE_MODE_REUSE)
		if resource is Shader:
			(resource as Shader).get_shader_uniform_list()
		if resource == null or log.messages.size() > before:
			failed += 1
			print("FAIL ", path)
	print("check_project: %d files, %d failed" % [paths.size(), failed])
	OS.remove_logger(log)
	get_tree().quit(1 if failed > 0 or paths.is_empty() else 0)


func _collect(folder: String) -> PackedStringArray:
	var found: PackedStringArray = []
	if FileAccess.file_exists(folder.path_join(".gdignore")): # the editor skips these too
		return found
	for name: String in DirAccess.get_files_at(folder):
		if TYPES.has(name.get_extension()):
			found.append(folder.path_join(name))
	for name: String in DirAccess.get_directories_at(folder):
		if not name.begins_with("."):
			found.append_array(_collect(folder.path_join(name)))
	return found
```

```bash
godot --headless --path . --import
godot --headless --path . res://tools/check_project.tscn
godot --headless --path . --fixed-fps 30 --script res://tests/run_tests.gd
godot --headless --path . --fixed-fps 144 --script res://tests/run_tests.gd   # same "state" line
godot --path . --script res://tools/light_probe.gd                            # needs a window
```

## 13. Tests

`tests/run_tests.gd` covers clearcoat, the spatial hash against brute force, the ray helper and a falling crate. The two frame rates must print the same `state`.

```gdscript
extends SceneTree
## godot --headless --path . --fixed-fps 30 --script res://tests/run_tests.gd

var _failed: int = 0


func _initialize() -> void:
	_run.call_deferred()


func _check(passed: bool, what: String) -> void:
	print("ok   " if passed else "FAIL ", what)
	_failed += 0 if passed else 1


func _run() -> void:
	_check(ProjectSettings.get_setting("physics/3d/physics_engine") == "Jolt Physics", "Jolt is set by name")
	_test_clearcoat()
	_test_horde()
	await _test_physics()
	quit(1 if _failed > 0 else 0)


func _test_clearcoat() -> void:
	var model: Node = (load("res://assets/crate.glb") as PackedScene).instantiate()
	var part: MeshInstance3D = model.find_child("Stud*", true, false) as MeshInstance3D
	var material: BaseMaterial3D = part.mesh.surface_get_material(0) as BaseMaterial3D
	_check(material.clearcoat_enabled and is_equal_approx(material.clearcoat, 1.0), "clearcoat survives the import")
	model.free()


func _test_horde() -> void:
	var horde: Horde = Horde.new()
	horde.setup(BoxMesh.new(), ShaderMaterial.new(), 7)
	for tick: int in 120:
		horde.step(1.0 / 60.0)
	var wrong: int = 0
	for index: int in horde.count:
		var expected: int = 0
		for other: int in horde.count:
			if other != index and horde.places[other].distance_to(horde.places[index]) < 0.5:
				expected += 1
		horde._rebuild_cells()
		wrong += 0 if horde.neighbours(index, 0.5).size() == expected else 1
	_check(wrong == 0, "spatial hash equals brute force")
	horde.free()


func _test_physics() -> void:
	var floor_body: StaticBody3D = StaticBody3D.new()
	var floor_shape: CollisionShape3D = CollisionShape3D.new()
	var floor_box: BoxShape3D = BoxShape3D.new()
	floor_box.size = Vector3(20.0, 1.0, 20.0)
	floor_shape.shape = floor_box
	floor_body.add_child(floor_shape)
	floor_body.position.y = -0.5
	root.add_child(floor_body)
	var crate: RigidBody3D = RigidBody3D.new()
	var crate_shape: CollisionShape3D = CollisionShape3D.new()
	crate_shape.shape = BoxShape3D.new()
	crate.add_child(crate_shape)
	crate.position = Vector3(0.0, 3.0, 0.0)
	crate.rotation = Vector3(0.4, 0.2, 0.7)
	root.add_child(crate)
	crate.apply_central_impulse(Vector3(2.0, 0.0, 1.0))
	for tick: int in 150:
		await physics_frame
	print("state ", var_to_bytes(crate.global_transform).hex_encode().md5_text())
	_check(crate.position.y > 0.45 and crate.position.y < 0.9, "the crate rests on the floor")
	var probe: GroundProbe = GroundProbe.new(1, [crate.get_rid()])
	var space: PhysicsDirectSpaceState3D = root.world_3d.direct_space_state
	_check(absf(probe.height(space, Vector3(5.0, 2.0, 5.0), 5.0)) < 0.01, "ground probe finds the floor")
	_check(is_nan(probe.height(space, Vector3(50.0, 2.0, 5.0), 5.0)), "ground probe reports a miss after a hit")
	var started: int = Time.get_ticks_usec()
	for call_index: int in 20000:
		probe.height(space, Vector3(5.0, 2.0, 5.0), 5.0)
	var reused: int = Time.get_ticks_usec() - started
	started = Time.get_ticks_usec()
	for call_index: int in 20000:
		space.intersect_ray(PhysicsRayQueryParameters3D.create(Vector3(5.0, 2.0, 5.0), Vector3(5.0, -3.0, 5.0)))
	print("rays: reused %d us, new objects %d us" % [reused, Time.get_ticks_usec() - started])
```

## 14. Checklist

- [ ] The five commands of section 12 pass, and both `state` lines match.
- [ ] The light probe prints a ratio of 3 or more.
- [ ] One diffuse GI source is active per scene.
- [ ] A varnished asset shows a sharp reflection beside a matte one, in the game and not only in Blender.
- [ ] Contact shadows and multi-bounce occlusion are on in the project settings, seen in a screenshot with and without them.
- [ ] No dense mesh has an automatic trimesh collider.
- [ ] Frame time per tier is measured in an exported release build.
