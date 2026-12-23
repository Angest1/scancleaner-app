#!/usr/bin/env python3
"""Deterministic asset finishing for headless Blender (4.x and 5.x).

One shared kit for every generator script: reset the scene, build PBR
materials, finish the geometry and export a clean GLB. The exporter refuses a
mesh that skipped the finish, so a flat-shaded, razor-edged asset cannot ship
by accident.

This file is duplicated byte for byte in `web-game-dev` and `desktop-game-dev`
because each skill installs on its own. Edit one copy, then copy it over the
other; the library self-test fails when they differ.

Command line (everything after `--` belongs to this script):

    blender -b --factory-startup --python-exit-code 1 \
        --python blender_polish.py -- --self-test
    blender -b --factory-startup --python-exit-code 1 \
        --python blender_polish.py -- --input raw.glb --output clean.glb
    blender -b --factory-startup --python-exit-code 1 \
        --python blender_polish.py -- --input any.glb --render-preview previews/any

As a library, from a generator script:

    import blender_polish as bp
    bp.reset_scene()
    paint = bp.make_pbr_material("Paint", (0.45, 0.05, 0.03), roughness=0.35,
                                 coat_weight=1.0)
    ...                               # build meshes, in metres
    bp.finish_scene(bevel_width=0.01)
    bp.export_glb("out/crate.glb")
"""

import argparse
import hashlib
import json
import math
import os
import struct
import sys
import tempfile

import bmesh
import bpy
import numpy as np
from mathutils import Vector

FINISH_MARK = "studio_finish"
# A bevel never takes more than this share of the thinnest side of a mesh, so a
# small piece gets a small bevel instead of none.
MAX_BEVEL_SHARE = 0.2
GLTF_OUTPUT_GROUP = "glTF Material Output"
# Direction from the subject to the camera, as (front, left, up) of the subject.
PREVIEW_VIEWS = {
    "front": (1.0, 0.0, 0.0),
    "left": (0.0, 1.0, 0.0),
    "right": (0.0, -1.0, 0.0),
    "back": (-1.0, 0.0, 0.0),
    "three_quarter": (1.0, 0.8, 0.45),
}


# --------------------------------------------------------------------- scene


def reset_scene():
    """Empty the file completely and set metric units, 1 unit = 1 metre."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    units = bpy.context.scene.unit_settings
    units.system = "METRIC"
    units.scale_length = 1.0
    units.length_unit = "METERS"


# ----------------------------------------------------------------- materials


def _set_input(node, names, value):
    """Set the first socket that exists. Blender 4.0 renamed several of them."""
    for name in names:
        if name in node.inputs:
            node.inputs[name].default_value = value
            return
    raise KeyError(f"{node.name}: none of these inputs exist: {names}")


def _occlusion_group():
    """The node group the glTF exporter reads to write `occlusionTexture`."""
    group = bpy.data.node_groups.get(GLTF_OUTPUT_GROUP)
    if group is None:
        group = bpy.data.node_groups.new(GLTF_OUTPUT_GROUP, "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    return group


def _image_node(tree, image, color_space):
    image.colorspace_settings.name = color_space
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    return node


def make_pbr_material(
    name,
    base_color,
    roughness=0.5,
    metallic=0.0,
    coat_weight=0.0,
    coat_roughness=0.05,
    emission_color=None,
    emission_strength=0.0,
    base_image=None,
    orm_image=None,
    normal_image=None,
    double_sided=False,
):
    """Principled BSDF material whose every input survives the glTF export.

    `base_color` is linear RGB. `orm_image` packs occlusion, roughness and
    metallic in R, G and B; occlusion goes to `occlusionTexture`, never into the
    base colour. Procedural shader nodes are not exported: bake them to an image.
    """
    material = bpy.data.materials.new(name)
    if material.node_tree is None:  # Blender 4.x; always on from 5.x
        material.use_nodes = True
    material.use_backface_culling = not double_sided  # exported as `doubleSided`
    tree = material.node_tree
    bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")

    _set_input(bsdf, ["Base Color"], (*base_color[:3], 1.0))
    _set_input(bsdf, ["Roughness"], roughness)
    _set_input(bsdf, ["Metallic"], metallic)
    if coat_weight > 0:
        _set_input(bsdf, ["Coat Weight", "Clearcoat"], coat_weight)
        _set_input(bsdf, ["Coat Roughness", "Clearcoat Roughness"], coat_roughness)
    if emission_color is not None:
        _set_input(bsdf, ["Emission Color", "Emission"], (*emission_color[:3], 1.0))
        _set_input(bsdf, ["Emission Strength"], emission_strength)

    if base_image is not None:
        node = _image_node(tree, base_image, "sRGB")
        tree.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    if orm_image is not None:
        node = _image_node(tree, orm_image, "Non-Color")
        split = tree.nodes.new("ShaderNodeSeparateColor")
        occlusion = tree.nodes.new("ShaderNodeGroup")
        occlusion.node_tree = _occlusion_group()
        tree.links.new(node.outputs["Color"], split.inputs["Color"])
        tree.links.new(split.outputs["Red"], occlusion.inputs["Occlusion"])
        tree.links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
        tree.links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    if normal_image is not None:
        node = _image_node(tree, normal_image, "Non-Color")
        normal = tree.nodes.new("ShaderNodeNormalMap")
        tree.links.new(node.outputs["Color"], normal.inputs["Color"])
        tree.links.new(normal.outputs["Normal"], bsdf.inputs["Normal"])
    return material


def _tileable_noise(size, seed, octaves=(4, 8, 16, 32)):
    """Seeded value noise in 0..1 that repeats without a seam."""
    rng = np.random.default_rng(seed)
    total = np.zeros((size, size))
    for index, cells in enumerate(octaves):
        grid = rng.random((cells, cells))
        t = np.arange(size) * cells / size
        low = t.astype(int)
        blend = t - low
        blend = blend * blend * (3 - 2 * blend)
        high = (low + 1) % cells
        top = grid[low][:, low] * (1 - blend) + grid[low][:, high] * blend
        bottom = grid[high][:, low] * (1 - blend) + grid[high][:, high] * blend
        total += (top * (1 - blend[:, None]) + bottom * blend[:, None]) / 2**index
    return (total - total.min()) / (total.max() - total.min())


def _packed_image(name, rgb):
    size = rgb.shape[0]
    image = bpy.data.images.new(name, size, size, alpha=False)
    pixels = np.ones((size, size, 4), dtype=np.float32)
    pixels[..., :3] = rgb
    image.pixels.foreach_set(pixels.ravel())
    image.update()
    image.pack()
    return image


def make_orm_image(name, roughness_range, metallic=0.0, size=256, seed=0):
    """ORM texture with real roughness variation and neutral occlusion."""
    low, high = roughness_range
    if high - low < 0.1:
        raise ValueError("roughness_range must span at least 0.1; a constant map reads as plastic")
    noise = _tileable_noise(size, seed)
    rgb = np.stack([np.ones_like(noise), low + noise * (high - low), np.full_like(noise, metallic)], axis=-1)
    return _packed_image(name, rgb)


def make_base_image(name, color_a, color_b, size=256, seed=1):
    """sRGB albedo that drifts between two hues, not between two greys."""
    noise = _tileable_noise(size, seed)[..., None]
    rgb = np.asarray(color_a[:3]) * (1 - noise) + np.asarray(color_b[:3]) * noise
    return _packed_image(name, rgb)


# ------------------------------------------------------------------ geometry


def _require_static(obj):
    if obj.type != "MESH":
        raise TypeError(f"{obj.name}: not a mesh")
    if obj.data.shape_keys or any(m.type == "ARMATURE" for m in obj.modifiers):
        raise ValueError(f"{obj.name}: skinned or morphed mesh; finish it before rigging")
    if obj.parent and any(abs(s - 1) > 1e-4 for s in obj.parent.matrix_world.to_scale()):
        raise ValueError(f"{obj.name}: parent is scaled; bevel widths would not be metres")


def _apply_transform(obj, location):
    if obj.data.users > 1:
        obj.data = obj.data.copy()
    with bpy.context.temp_override(
        object=obj, active_object=obj, selected_objects=[obj], selected_editable_objects=[obj]
    ):
        bpy.ops.object.transform_apply(location=location, rotation=True, scale=True)


def _clean_mesh(mesh, merge_distance):
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=merge_distance)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=merge_distance)
    loose = [v for v in bm.verts if not v.link_faces]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()


def _ensure_uvs(mesh, tiles_per_metre):
    """Box projection in metres: every asset gets the same texel density.

    These UVs overlap, so a mesh that needs a baked map must bring its own
    unwrap.
    """
    if mesh.uv_layers:
        return
    layer = mesh.uv_layers.new(name="UVMap")
    axes = {0: (1, 2), 1: (0, 2), 2: (0, 1)}
    for polygon in mesh.polygons:
        dominant = max(range(3), key=lambda axis: round(abs(polygon.normal[axis]), 5))
        u, v = axes[dominant]
        for loop in polygon.loop_indices:
            position = mesh.vertices[mesh.loops[loop].vertex_index].co
            layer.uv[loop].vector = (position[u] * tiles_per_metre, position[v] * tiles_per_metre)


def _snap_uvs(mesh):
    """Round UVs to 1/16384. The Bevel modifier interpolates them with noise in
    the last bit, which is enough to change the exported file on every run."""
    for layer in mesh.uv_layers:
        values = np.empty(len(layer.uv) * 2, dtype=np.float32)
        layer.uv.foreach_get("vector", values)
        layer.uv.foreach_set("vector", np.round(values * 16384) / 16384)


def apply_studio_finish(
    obj,
    bevel_width=0.01,
    segments=2,
    angle_deg=30.0,
    apply_location=False,
    merge_distance=1e-5,
    tiles_per_metre=1.0,
):
    """Apply transforms, bevel by angle, weight the normals and bake it all.

    `bevel_width` is in metres. It shrinks on thin meshes and is never dropped.
    Pass `apply_location=True` only when the pivot should be the world origin.
    Objects that share a mesh get their own copy: finish the source piece once
    and instance it in the engine. Run it on raw geometry: a second pass would
    bevel the bevels. Returns the triangle count.
    """
    _require_static(obj)
    if obj.get(FINISH_MARK):
        raise ValueError(f"{obj.name}: already finished")
    if bevel_width <= 0 or segments < 1:
        raise ValueError("bevel_width must be > 0 and segments >= 1")
    _apply_transform(obj, apply_location)
    _clean_mesh(obj.data, merge_distance)
    if not obj.data.polygons:
        raise ValueError(f"{obj.name}: no faces left after cleanup")
    _ensure_uvs(obj.data, tiles_per_metre)

    thinnest = min((d for d in obj.dimensions if d > 1e-4), default=0.0)
    width = min(bevel_width, thinnest * MAX_BEVEL_SHARE)

    bevel = obj.modifiers.new("Studio Bevel", "BEVEL")
    bevel.width = width
    bevel.segments = segments
    bevel.limit_method = "ANGLE"
    bevel.angle_limit = math.radians(angle_deg)
    bevel.use_clamp_overlap = True
    bevel.face_strength_mode = "FSTR_AFFECTED"
    bevel.miter_outer = "MITER_ARC"

    weighted = obj.modifiers.new("Studio Normals", "WEIGHTED_NORMAL")
    weighted.mode = "FACE_AREA"
    weighted.weight = 50
    weighted.keep_sharp = True
    weighted.use_face_influence = True

    obj.data.polygons.foreach_set("use_smooth", [True] * len(obj.data.polygons))
    depsgraph = bpy.context.evaluated_depsgraph_get()
    baked = bpy.data.meshes.new_from_object(
        obj.evaluated_get(depsgraph), preserve_all_data_layers=True, depsgraph=depsgraph
    )
    source = obj.data
    obj.modifiers.clear()
    obj.data = baked
    if source.users == 0:
        bpy.data.meshes.remove(source)
    _snap_uvs(baked)
    baked.name = obj.name  # after the removal, so Blender adds no ".001" suffix
    obj[FINISH_MARK] = 1
    baked.calc_loop_triangles()
    return len(baked.loop_triangles)


def finish_scene(**options):
    """Finish every mesh in the scene, in name order. Returns triangles by name."""
    meshes = sorted((o for o in bpy.context.scene.objects if o.type == "MESH"), key=lambda o: o.name)
    return {obj.name: apply_studio_finish(obj, **options) for obj in meshes}


# -------------------------------------------------------------------- export


def read_glb_json(path):
    with open(path, "rb") as handle:
        magic, _version, _length = struct.unpack("<4sII", handle.read(12))
        size, kind = struct.unpack("<I4s", handle.read(8))
        if magic != b"glTF" or kind != b"JSON":
            raise ValueError(f"{path}: not a binary glTF")
        return json.loads(handle.read(size))


def export_glb(path, allow_unfinished=()):
    """Write a GLB with no cameras, lights or animation, atomically.

    Raises when a mesh skipped `apply_studio_finish`, unless its name is in
    `allow_unfinished` (skinned characters, foliage cards). Compression belongs
    to the engine-specific step that follows, not here.
    """
    path = os.path.abspath(path)
    if not path.lower().endswith(".glb"):
        raise ValueError("output path must end in .glb")
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if not meshes:
        raise ValueError("nothing to export: the scene has no meshes")
    raw = sorted(o.name for o in meshes if not o.get(FINISH_MARK) and o.name not in allow_unfinished)
    if raw:
        raise ValueError(f"meshes without apply_studio_finish: {', '.join(raw)}")
    bare = sorted(o.name for o in meshes if not any(slot.material for slot in o.material_slots))
    if bare:
        raise ValueError(f"meshes without a material: {', '.join(bare)}")

    wanted = {
        "export_format": "GLB",
        "use_selection": False,
        "export_apply": False,
        "export_yup": True,
        "export_normals": True,
        "export_tangents": any(
            n.type == "NORMAL_MAP" for m in bpy.data.materials if m.node_tree for n in m.node_tree.nodes
        ),
        "export_cameras": False,
        "export_lights": False,
        "export_animations": False,
        "export_extras": False,
    }
    os.makedirs(os.path.dirname(path), exist_ok=True)
    partial = path[:-4] + ".partial.glb"
    try:
        bpy.ops.export_scene.gltf(filepath=partial, **wanted)
        os.replace(partial, path)
    finally:
        if os.path.exists(partial):
            os.remove(partial)
    return path


# ------------------------------------------------------------------ previews


def _preview_bounds(objects):
    depsgraph = bpy.context.evaluated_depsgraph_get()
    corners = []
    for obj in objects:
        evaluated = obj.evaluated_get(depsgraph)
        mesh = evaluated.to_mesh()
        points = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", points)
        points = points.reshape(-1, 3)
        evaluated.to_mesh_clear()
        if len(points):
            world = points @ np.array(obj.matrix_world.to_3x3()).T + np.array(obj.matrix_world.translation)
            corners += [world.min(axis=0), world.max(axis=0)]
    if not corners:
        raise ValueError("nothing to preview: the scene has no visible mesh")
    return Vector(np.min(corners, axis=0).tolist()), Vector(np.max(corners, axis=0).tolist())


def _set_preview_engine(render):
    for engine in ("BLENDER_EEVEE", "BLENDER_EEVEE_NEXT"):  # 5.x and 4.2+ use different names
        try:
            render.engine = engine
            return
        except TypeError:
            continue
    render.engine = "CYCLES"


def render_previews(folder, front="-Y", close_ups=None, size=1024):
    """Render orthographic views to PNG and return their paths by view name.

    `front` is the way the subject faces in Blender: "-Y" exports as glTF +Z,
    "+Y" as glTF -Z. Left and right are the subject's own sides. Every full view
    has the same scale, written to `views.json` in metres per pixel, so a
    silhouette can be measured on the image. `close_ups` adds views as
    `{name: (centre, width_in_metres, (front, left, up))}`. The scene is restored.
    """
    if front not in ("-Y", "+Y"):
        raise ValueError('front must be "-Y" or "+Y"')
    folder = os.path.abspath(folder)
    os.makedirs(folder, exist_ok=True)
    scene, render = bpy.context.scene, bpy.context.scene.render
    # The glTF importer adds a mesh to draw bones with; it is not part of the asset.
    shapes = {b.custom_shape for o in scene.objects if o.type == "ARMATURE" for b in o.pose.bones}
    meshes = [o for o in scene.objects if o.type == "MESH" and not o.hide_render and o not in shapes]
    low, high = _preview_bounds(meshes)
    centre, extent = (low + high) / 2, high - low
    reach = max(extent.length, 0.01)
    ahead = Vector((0.0, -1.0 if front == "-Y" else 1.0, 0.0))
    left = Vector((0.0, 0.0, 1.0)).cross(ahead)

    # The widest full view fits with a margin; the others share its scale.
    width = max(extent.x, extent.y, extent.z, math.hypot(extent.x, extent.y)) * 1.08
    views = {name: (centre, width, direction) for name, direction in PREVIEW_VIEWS.items()}
    views.update({name: (Vector(c), w, d) for name, (c, w, d) in (close_ups or {}).items()})

    settings = {
        render: ("engine", "resolution_x", "resolution_y", "resolution_percentage", "filepath", "film_transparent"),
        render.image_settings: ("file_format", "color_mode"),
        scene: ("camera", "world"),
    }
    saved = [(owner, name, getattr(owner, name)) for owner, names in settings.items() for name in names]
    saved += [(shape, "hide_render", shape.hide_render) for shape in shapes if shape]
    created = []

    def add(name, data):
        obj = bpy.data.objects.new(name, data)
        scene.collection.objects.link(obj)
        created.append(obj)
        return obj

    def point(obj, direction):
        obj.rotation_mode = "QUATERNION"
        obj.rotation_quaternion = (-direction).to_track_quat("-Z", "Y")

    def to_world(direction):
        f, l, u = direction
        return (ahead * f + left * l + Vector((0.0, 0.0, u))).normalized()

    world = bpy.data.worlds.new("Preview World")
    report = {}
    try:
        for shape in filter(None, shapes):
            shape.hide_render = True
        _set_preview_engine(render)
        render.resolution_x = render.resolution_y = size
        render.resolution_percentage = 100
        render.film_transparent = False
        render.image_settings.file_format = "PNG"
        render.image_settings.color_mode = "RGB"
        if world.node_tree is None:
            world.use_nodes = True
        background = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
        background.inputs["Color"].default_value = (0.42, 0.42, 0.42, 1.0)
        scene.world = world
        camera = add("Preview Camera", bpy.data.cameras.new("Preview Camera"))
        camera.data.type = "ORTHO"
        camera.data.clip_start = reach * 0.01
        camera.data.clip_end = reach * 6
        scene.camera = camera
        sun = add("Preview Sun", bpy.data.lights.new("Preview Sun", "SUN"))
        sun.data.energy = 3.0
        sun.data.angle = math.radians(5)
        if hasattr(sun.data, "shadow_maximum_resolution"):
            # The default of 1 mm cuts visible teeth into the shadows of a small asset.
            sun.data.shadow_maximum_resolution = min(0.001, max(0.0001, reach / 4000))
        for name, (target, wide, direction) in views.items():
            towards = to_world(direction)
            camera.location = Vector(target) + towards * reach * 3
            point(camera, towards)
            camera.data.ortho_scale = wide
            # The key light follows the camera, high and to one side, so every
            # view shows form instead of a lit side and a black one.
            side = Vector((0.0, 0.0, 1.0)).cross(towards)
            point(sun, (towards + side * 0.7 + Vector((0.0, 0.0, 0.9))).normalized())
            render.filepath = os.path.join(folder, f"{name}.png")
            bpy.ops.render.render(write_still=True)
            report[name] = {"file": f"{name}.png", "metres_per_pixel": wide / size}
    finally:
        for obj in created:
            data = obj.data
            bpy.data.objects.remove(obj)
            (bpy.data.cameras if isinstance(data, bpy.types.Camera) else bpy.data.lights).remove(data)
        for owner, name, value in saved:
            setattr(owner, name, value)
        bpy.data.worlds.remove(world)
    with open(os.path.join(folder, "views.json"), "w", encoding="utf-8") as handle:
        json.dump({"size_metres": [round(v, 4) for v in extent], "front": front, "views": report}, handle, indent=2)
    return {name: os.path.join(folder, item["file"]) for name, item in report.items()}


# ----------------------------------------------------------------- self-test


def _build_sample():
    reset_scene()
    wood = make_pbr_material(
        "Wood",
        (1, 1, 1),
        base_image=make_base_image("WoodBase", (0.36, 0.20, 0.10), (0.52, 0.33, 0.16)),
        orm_image=make_orm_image("WoodOrm", (0.45, 0.85)),
    )
    lacquer = make_pbr_material("Lacquer", (0.45, 0.02, 0.02), roughness=0.4, coat_weight=1.0)
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, 0.5))
    crate = bpy.context.object
    crate.name, crate.scale = "Crate", (1.2, 0.8, 1.0)
    crate.data.materials.append(wood)
    # A small mirrored piece: it must keep a bevel and outward normals.
    bpy.ops.mesh.primitive_cube_add(size=1, location=(1.5, 0, 0.05))
    stud = bpy.context.object
    stud.name, stud.scale = "Stud", (-0.1, 0.1, 0.1)
    stud.data.materials.append(lacquer)


def _signed_volume(mesh):
    bm = bmesh.new()
    bm.from_mesh(mesh)
    volume = bm.calc_volume(signed=True)
    bm.free()
    return volume


def self_test():
    with tempfile.TemporaryDirectory() as folder:
        digests = []
        for run in range(6):
            _build_sample()
            if run == 0:
                try:
                    export_glb(os.path.join(folder, "raw.glb"))
                except ValueError as error:
                    assert "apply_studio_finish" in str(error)
                else:
                    raise AssertionError("an unfinished mesh was exported")
            triangles = finish_scene(bevel_width=0.02)
            for name in ("Crate", "Stud"):
                obj = bpy.data.objects[name]
                assert triangles[name] > 12, f"{name} has no bevel"
                assert _signed_volume(obj.data) > 0, f"{name} is inside out"
                assert all(abs(s - 1) < 1e-6 for s in obj.scale), f"{name} kept its scale"
            crate = bpy.data.objects["Crate"].data
            # Weighted normals keep the large faces flat right up to the bevel.
            largest = max(crate.polygons, key=lambda p: p.area)
            for index in largest.loop_indices:
                tilt = crate.corner_normals[index].vector.angle(largest.normal)
                assert tilt < math.radians(1), f"large face shading bends by {math.degrees(tilt):.1f} deg"
            path = export_glb(os.path.join(folder, f"run{run}.glb"))
            with open(path, "rb") as handle:
                digests.append(hashlib.sha256(handle.read()).hexdigest())
        assert len(set(digests)) == 1, "identical runs produced different files"

        before = sorted(o.name for o in bpy.data.objects)
        shots = render_previews(os.path.join(folder, "previews"), close_ups={"detail": ((0, 0, 0.4), 0.3, (1, 0, 0))}, size=64)
        assert sorted(shots) == sorted([*PREVIEW_VIEWS, "detail"])
        assert all(os.path.getsize(shot) > 0 for shot in shots.values())
        assert sorted(o.name for o in bpy.data.objects) == before, "the preview left objects behind"

        gltf = read_glb_json(path)
        materials = {m["name"]: m for m in gltf["materials"]}
        assert "KHR_materials_clearcoat" in materials["Lacquer"]["extensions"]
        assert "extensions" not in materials["Wood"], "unused extension exported"
        assert not any(m.get("doubleSided") for m in materials.values())
        assert "occlusionTexture" in materials["Wood"]
        assert "metallicRoughnessTexture" in materials["Wood"]["pbrMetallicRoughness"]
        assert "cameras" not in gltf and "KHR_lights_punctual" not in gltf.get("extensionsUsed", [])
        for mesh in gltf["meshes"]:
            for primitive in mesh["primitives"]:
                assert {"POSITION", "NORMAL", "TEXCOORD_0"} <= set(primitive["attributes"])
                assert "COLOR_0" not in primitive["attributes"]
    print(f"blender_polish self-test: OK (Blender {bpy.app.version_string}, triangles {triangles})")


def main(argv):
    parser = argparse.ArgumentParser(prog="blender_polish.py", description="Finish and export GLB assets.")
    parser.add_argument("--self-test", action="store_true", help="build, finish and export a sample, then check it")
    parser.add_argument("--input", help="static .glb or .gltf to finish")
    parser.add_argument("--output", help="destination .glb")
    parser.add_argument("--render-preview", metavar="FOLDER", help="write orthographic PNGs of the result")
    parser.add_argument("--front", choices=("-Y", "+Y"), default="-Y", help="way the subject faces (default -Y)")
    parser.add_argument("--bevel", type=float, default=0.01, help="bevel width in metres (default 0.01)")
    parser.add_argument("--segments", type=int, default=2, help="bevel segments (default 2)")
    args = parser.parse_args(argv)
    if args.self_test:
        self_test()
        return
    if not args.input or not (args.output or args.render_preview):
        parser.error("use --self-test, or give --input with --output, --render-preview or both")
    if args.output and os.path.abspath(args.input) == os.path.abspath(args.output):
        parser.error("--output must differ from --input: the source asset is never overwritten")
    reset_scene()
    bpy.ops.import_scene.gltf(filepath=os.path.abspath(args.input))
    if not args.output:  # look only: skinned and finished assets are accepted
        print(json.dumps({"previews": render_previews(args.render_preview, front=args.front)}))
        return
    triangles = finish_scene(bevel_width=args.bevel, segments=args.segments)
    print(json.dumps({"output": export_glb(args.output), "triangles": triangles}))
    if args.render_preview:
        print(json.dumps({"previews": render_previews(args.render_preview, front=args.front)}))


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
