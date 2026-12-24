# Organic Characters From Code

A method that produced a 39,000-triangle quadruped with a skeleton, five shape keys and all proportions within 5 % of its reference, using only `bpy` and `numpy`. Numbers are from a 23 cm animal in Blender 5.2: scale them with the size of yours.

## Order

`measure reference → anatomy values → implicit surface → mesh → skeleton → weights → shape keys → UVs → freeze → maps`

Everything before "freeze" may change the vertex order. Nothing after it may. Finish the face before freezing: it is the part people judge, and the part that is usually late.

## 1. Anatomy is data

Keep all sizes in one dataclass, in the frame of the reference sheet (distance behind the nose, height, half width), in centimetres. The builder converts to metres and to the front axis. A new variant is a new set of values, not new code.

- Torso: sections with top, bottom and half width, interpolated with a monotone cubic (PCHIP), so there is no bulge between sections.
- Limbs, neck and tail: Catmull-Rom curves with an elliptic radius per point.
- Skull, cheeks, shoulder blades, haunches: ellipsoids with their own rotation and blend radius.
- Hollows: the same shapes, subtracted.

## 2. One implicit surface

Evaluate each part as a signed distance and join them with a smooth minimum. The blend radius decides whether a join reads as muscle or as clay: small at toes and lips, large at shoulder and thigh. Evaluate each part only inside its bounding box, or the grid takes minutes.

Metaballs and the Skin modifier are faster to write but give no control over the join, and both lose the face.

## 3. Mesh

- Extract quads with surface nets on half of the body, then mirror. Left and right are exactly equal, and the vertex map between sides is free.
- A single grid cannot be fine enough for eyelids and coarse enough for the flank. Warp the grid towards the face and paws, and then split the marked face quads in four. Warping alone is not enough.
- Put real edge loops on the features: lid line, lip line, ear rim. Move the nearest vertices onto the line, then add a strip of even quads beside it (0.5 to 0.7 mm). Without the strip, rims look like saw teeth, and more smoothing does not help.
- Mesh thin shells such as ears as a solid, place the rim on the known outline, and only then hollow them. Relaxing a thin shell eats its edge.
- Remove orphan vertices before placing the soles on the ground: one of them was enough to leave the animal 2 mm in the air.
- Check: one connected piece, zero open edges, zero non-manifold edges.

The face needs its own review against a close-up, in fractions of the face width: eye opening, eye spacing, nose width, whisker pads. A head can pass every size check and still have small round eyes, no nose leather and needle ears. One such pass changed the eye opening from 0.16 to 0.19 of the face width, and the model stopped looking like a toy.

Eyeballs are separate meshes in real sockets, with a well behind the lids so no gap shows. Whiskers are separate too.

Eyes, measured on several photographs of the real species and not on one drawing:

- Shape: height over width, tilt of the long axis, pointed inner corner, width of the pupil and of the dark lid rim. A round opening with a thick rim looks like a toy, and a wide pupil hides the fault.
- Direction: the opening faces partly outwards. If its plane faces straight forward, the front view is perfect and the animal looks asleep in profile. Accept an eye only after the front, three-quarter and side views.
- Expression: a frown can come from paint. Dark forehead lines that run into the inner corner, or a hollow above it, read as anger on any eye shape.

## 4. Skeleton and weights

- Place joints from the same anatomy values as the surface, and test that every joint is inside the body in every growth stage. Exceptions, such as eyes, are written in the contract.
- Assign weights by region first, so a leg cannot take skin from the other leg or from the tail, and then spread them over the mesh. Distance alone always leaks.
- Test the numbers as well as the images. Renders did not show weights that leaked a little, nor a spine bone that no vertex followed. A script found both.
- Pose at least: deep crouch, head turned, jaw open, one front and one hind leg strongly bent, tail raised. Write down the poses the rig cannot do, and limit them in the engine.

Linear skinning with four bones always collapses somewhere at extreme angles. Behind the elbow and under a raised tail are the usual places. Use a corrective shape key or a joint limit, not more smoothing.

## 5. Growth and expression

- Deform the mesh and the joints with the same function, and write the joints of each stage to a file. The engine moves the bones when it changes the stage.
- Growth needs much wider weight blending than posing, or the flank and throat crease.
- Shape keys add in a straight line. An eyelid that closes on the adult stays partly open on a cub with larger eyes. Test each expression on each stage. Correct it with a third key or with a factor per stage stored beside the joints.
- Eyes, whiskers and accessories need the same growth keys or their own fit.
- Turn the eye bones in every stage as a test: each eyeball vertex has weight 1 on its own bone, the joint is at the centre of the ball, and nothing comes through the lids. Two eyeballs that crossed the middle of the head took each other's weights, and the joint of the cub was off centre. No still image showed either fault.

### Variants of one face

Sex, breed or age can be a deformation of the frozen mesh: same vertex order, UVs, weights, bones and keys, with one preset of named values per variant. One bake then fits all of them, shape and paint can be worked on at the same time, and a change of taste is a change of numbers.

- Agree on labelled reference photos before modelling. Two photos contradicted each other here, and guessing cost a full pass.
- Real differences are small. Exaggerate them 1.5 to 2 times so they read at game distance; at 3.7 times a calm male looked like a villain.
- Compare the variants with textures on, beside the photos. In clay both looked right while the textured eyes were wrong.
- Give each variant its own joints file, and make the contract check require it.
- When you merge vertices of an exported file, compare them in every shape key. Closed lips share positions at rest and would be welded.

### Doll-like faces

When the direction is charm, keep the anatomy of the species and move few things. These values were approved by a user on a cat, as fractions of the head width:

| Feature | Rejected as ugly | Approved |
|---|---|---|
| Distance between eye centres | 0.35 | 0.41 (the concept had 0.42) |
| Eye opening, width by height | narrow | 0.20 x 0.17; a calmer male 0.18 x 0.14 |
| Nose width | larger | 0.13 to 0.15 |

- Add a larger iris, two painted catchlights, rounded ear tips, a pale ear lining that also shows in profile, and clean markings with a pale ring round the eye.
- Keep the muzzle full. It needs two round pads that hang over the lip, a groove under the nose, and a chin below and slightly behind them. Moving the nose back and the chin forward to shorten the face flattens the pads, and the mouth looks sunken.
- A smile belongs to the far ends of the mouth. Raising the corners 2.4 mm in a narrow area beside the pads pinched them from below and left two notches. A wide, weak lift (1.3 mm here), away from the pads, reads as a smile.
- Measure relief as well as proportions: how far forward the skin is, by height, at the midline and through each pad, for the old and the new version. The front view hides a flat muzzle; three quarters and profile show it.
- Large deformations belong to wide areas. When a stroke moves the skin by more than a third of its own radius, look for a pinch beside it.

## 6. Rigid accessories

- Hang the accessory from the bone that dominates the skin under it, not from the one with the expected name. For a collar that was the second neck bone; the first cut 5 mm into the neck when the head turned.
- Export it with the origin at the head of that bone and in the rest space of the bone, so an attachment with an identity transform places it. Prove it by importing both files again.
- Leave the clearance that the fur needs (2.5 mm here), and measure it with a BVH at rest, in each growth stage and in the bent poses.
- A rigid ring does not follow a neck that bends. Look at the result with fur before adding bones to it.
- Finish the bevels first and add the fit keys afterwards: `apply_studio_finish` refuses meshes with shape keys.

## 7. UVs

Seams go where nobody looks: belly, inner legs, under the chin, back of the ears. Give the face more density than its area deserves (1.75 times worked). Rasterise the triangles and count texels covered twice: the result must be zero, because a bake writes both.

Compare the density on both sides of each seam before freezing. A head with twice the density of the neck leaves a visible step in the sharpness of the hair, and no texture work removes it later.

## 8. Maps

Write a bake script of its own: albedo, occlusion-roughness-metal, normal, and for furry animals a fourth map with the hair direction (tangent space) and length for the engine's fur shader.

- Rasterise the UV triangles to get position, normal and tangent per texel, and compute every pattern in rest-pose 3D space. Patterns then cross seams, and left and right differ as they do in a real animal.
- Define one direction field for the hair (nose to tail, down the legs, along the tail). Stripes, noise and strands all follow it. Without it, a coat looks like camouflage or stone.
- Draw strokes, not noise: 500,000 short strokes at twice the final size, averaged down. Colour each stroke from the marking under its middle, so the edges of the markings interlock like hair without a blur. Strokes of 0.56 cm worked; longer ones smeared the stripes.
- Know the texel size before promising detail. At 2048 on a 23 cm animal it is about 0.27 mm, and a real hair is thinner. Leave the finest level to the fur shader.
- At a seam, map each edge onto its twin island for the strokes and for the dilation (24 px).
- Measure mean colours on the first render and compare them with the same areas of the reference. By eye the accent colours came out too saturated. Check the maximum albedo as a number too.
- Blender's exported tangents change in the last digits between runs, so compare the hashes of the maps, and compare the GLB by its data instead of by its bytes.
- Render closed eyes, open mouth, nape, belly and soles early. They show faults that the standard views hide.

A bake proves the markings, not the fur: without shells or cards the outline stays smooth and the animal looks like a painted figure. Tell the user that before asking for approval. The opposite is also true: fur does not repair a wrong eye or skull.

### Repainting one region

A new face does not need a new bake. Paint the head again over the baked maps, in the neutral pose, so the same maps fit every variant. Keep the clean baked maps where they cannot be lost: they are the input, and maps already painted cannot be used twice. A preview folder outside version control is not a safe place for them.

## 9. Speed

Cache the neutral mesh and rebuild only the face deformation. That made one attempt take 10 to 40 s. Run the official builds once, after the front, three-quarter and profile views and the open mouth have passed.

Work with 512 px previews and an untextured clay material, and rebuild only what changed. A full build with all previews took 73 s, and a single view takes 2 to 3 s. Run one Blender process at a time on a machine with little free memory.
