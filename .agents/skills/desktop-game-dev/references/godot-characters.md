# Godot 4.8: Close-Up Characters

Growth stages, shell fur, eyes and procedural motion for a character that the camera sees from near. Everything here ran on Godot 4.8 Forward+ (Radeon RX 5500 XT) with a 23 cm quadruped of 38,600 triangles, 39 bones and five blend shapes. How to make such a model from code is in `procedural-game-pipeline`.

## 1. Small subjects

Defaults are tuned for rooms, not for an animal of 20 cm.

| Setting | Default problem | Value that worked |
|---|---|---|
| `directional_shadow_pancake_size` | 20 m: the penumbra is measured over it, so shadows turn to noise | 1.0 |
| `directional_shadow_max_distance` | texels too large | the size of the visible set |
| Shadow splits | four cost a millisecond more | two |
| SSAO radius | dirty halo round the whole body | centimetres, a fraction of the body |
| Camera near plane and lens | the near plane cuts the face, a wide lens swells the muzzle | small near plane, 26 degrees for a portrait |

A shadow map is still too coarse for an eyelid of 1 mm: its edge cuts the iris in a straight line. Use `shadows_disabled` in the eye shader and draw the shadow of the lid there.

The centre of a panorama faces `+Z`. Turn it with `environment.sky_rotation` until a bright panel gives one highlight in the eyes.

## 2. Growth by blend shape

A blend shape moves the skin and leaves the bones. Set, for the same mix of stages, the bone rests and the bind poses of a duplicated `Skin` that all meshes of the character share. `joints` holds the head of each bone in skeleton space for that mix, and `_rest_basis` the unchanged orientations.

```gdscript
var rests: Array[Transform3D] = []
for bone: int in skeleton.get_bone_count():
	rests.append(Transform3D(_rest_basis[bone], joints[bone]))
	var parent: int = skeleton.get_bone_parent(bone)
	skeleton.set_bone_rest(bone, rests[bone] if parent < 0 else rests[parent].affine_inverse() * rests[bone])
skeleton.reset_bone_poses()
for bind: int in _skin.get_bind_count():
	var bone: int = _skin.get_bind_bone(bind)
	if bone < 0:
		bone = skeleton.find_bone(_skin.get_bind_name(bind))
	_skin.set_bind_pose(bind, rests[bone].affine_inverse())
```

Rests, binds and key follow the same straight line, so the change can be a tween of half a second. The test: at rest, the skinned vertices equal the blended ones. The largest error was 0.01 mm.

## 3. Shell fur

- **One mesh, many passes.** Give a second `MeshInstance3D` the same mesh, `Skin` and skeleton, and chain one material per layer with `next_pass`. Skinning and blend shapes are then computed once. Turn its shadow casting off. Mirror every blend-shape value on it.
- **Discard, not blending.** Opaque layers with `discard` write depth and motion vectors: no sorting, and TAA can follow the animal.
- **Fill the gaps between layers.** From near, each hair looks like a pile of scales. Let each pixel use a random height between its layer and the one below, with noise that changes every frame, and let TAA average it.
- **Hair direction** comes from the baked map (tangent space), plus some gravity, plus a small random turn per lock. Stretch the hair cells along it. Without locks the coat looks like carpet; with thick locks on the face it looks like plush.
- **Length** comes from the same map. Fade it to zero at nose, lids, pads and lips. Keep hair on the face and paws shorter, finer and flatter than on the body.
- **Closed lips.** Hair at full length crosses the seam as pale crumbs, and no hair at all leaves a grey line. Find the vertices of both lips by their distance at rest and their movement in the `jaw_open` shape, write the length into the vertex colour, and leave about a third of the hair on the closed part (0.35 worked; 0.6 left crumbs and 0.15 showed the line).
- **Darken the roots by the colour of the hair.** The same factor for all turns white fur grey and noisy. Take one albedo sample per hair, near its root, or the markings wash out.
- **Hairs thinner than a pixel** must merge into thicker ones as the camera moves away, like mip levels, or the coat turns to moire. Also drop layers with distance.
- **Accessories.** Pass the plane of a strap to the shader in the space of its bone, and limit the height of the hair there.

Measured at 1920x1080 for the whole scene: 14 layers took 7 to 7.6 ms with the body in view and 11.3 ms with the face filling the screen; 28 layers took 12 and 18 ms. Cost follows the pixels covered, so set the budget with the closest camera the game allows.

## 4. Eyes

- Two layers in one shader: an iris displaced by refraction through the cornea, with roughness 0.55 and no specular, and `CLEARCOAT = 1.0` with `CLEARCOAT_ROUGHNESS` 0.02 as the wet surface.
- One highlight. If the sky already gives one, leave the sun out of the specular in `light()`.
- The pupil sets the mood: a thin slit looks hostile and a wider one looks calm. Drive it with the light level and with slow changes of attention.
- For a doll-like character, paint the catchlights in the shader instead: a large one and a small one opposite. The light then does not decide whether the eyes look alive. Compare their size on the imported model: a mesh exported without tangents gave catchlights about 15 % smaller than the preview.
- A thick dark band under the upper lid reads as anger. Lighten it before touching the mesh.

## 5. Motion

- Few keys with `INTERPOLATION_MAKIMA` give holds without overshoot. Put a procedural layer over them in a `SkeletonModifier3D`: breathing, ears, gaze, weight shift, and a tail that passes the movement down its chain with a delay. Different periods and random pauses hide the loop.
- The pose made by a modifier can only be read during `skeleton_updated`. Later, the skeleton returns the pose from before the modifier. Anything that follows a bone from a script must read it there.
- Set `physics_interpolation_mode` to off on a character that is animated per drawn frame, or attachments trail behind their bone.
- Two-bone IK keeps the feet in place while the body moves. Measure the drift of the sole vertices, not of the bones: 0.03 mm in one minute of idle and 0.2 mm in the crouch.
- `blink` needs its factor per growth stage (see `procedural-game-pipeline`).

## 6. Importing variants

- A GLB with embedded textures makes Godot write a copy of each one beside it. For a variant that uses the maps of another character, set `gltf/embedded_image_handling=0` in its `.import`.
- Load previews through the same resource class as the game. A preview that read its own JSON ignored malformed iris colours without a warning; they would have changed the approved eyes when they reached the `.tres`. `Color` in a `.tres` needs its four components.

## 7. Measuring

Read the GPU time with `viewport_set_measure_render_time`, with vsync off, and print the median together with the minimum. If they differ, something else is using the GPU: an open browser raised the median two to four times. TAA hides faults in still images, so judge ghosting while the camera orbits fast.
