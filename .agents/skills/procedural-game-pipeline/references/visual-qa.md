# Visual Review Loop

`generator → contract check → preview renders → comparison → correction`, at most three passes, then the user decides.

## Renders

`blender_polish.py` has the renderer. In a generator:

```python
import blender_polish as bp

bp.render_previews("tmp_previews/hero", front="+Y", close_ups={
    "face": ((0.0, 0.12, 0.19), 0.12, (1.0, 0.0, 0.0)),  # centre, width in metres, (front, left, up)
})
```

For a file that already exists, skinned or not:

```bash
blender -b --factory-startup --python-exit-code 1 --python blender_polish.py -- \
    --input hero.glb --front +Y --render-preview tmp_previews/hero
```

It writes `front`, `left`, `right`, `back` and `three_quarter` at one scale, plus `views.json` with the size in metres and the metres per pixel. The light follows the camera, so views are comparable with each other. They are not the look of the game: final light is judged in the engine.

Render four sets: rest pose, each growth stage, extreme poses (deep crouch, full stretch, head turned, jaw open), and the finished asset with its maps. Keep `tmp_previews/` out of version control, except the approved set if the project decides so.

## Comparison

Go in this order and stop at the first level that fails. A later level cannot repair an earlier one.

1. **Proportion.** Measure on the side view: height, body length, leg length, head length, tail. Compare the ratios with the reference, not the pixels. Above 5 % of difference, correct it before looking further.
2. **Silhouette.** Fill the shape in black and put it beside the reference. The species must be clear without colour.
3. **Form.** Are the masses of shoulder, ribcage, belly, hip and cheek there? Are the joints where the bones are?
4. **Surface.** Flat facets, pinches, stretched UVs, seams.
5. **Markings.** Position first, colour second, edge softness third.
6. **Face.** Eye size, spacing and direction decide whether it looks alive. Judge it from the front, at three quarters and from the side, with textures, beside photographs.

For a revision, use one board: rows are front, three quarters and profile; columns are reference, current and proposal. Take the last two from the engine with the same camera, light and pose. Crop the reference to the same framing. Then add a close-up of each changed region, for old and new. Ask of each region whether the current version was better there, and say so to the user instead of waiting for them to find it.

Name the columns with neutral words. A viewer that switches between the versions with keys helps the user more than extra images.

Reference drawings are not orthographic and views disagree with each other. A difference that also exists between two references is not an error.

## Record

`docs/ASSET_ISSUES.md`:

```markdown
| Date | Asset | View | Difference | Cause | Decision |
|---|---|---|---|---|---|
```

`Decision` is one of: fixed in pass N, accepted by the user, deferred to a milestone. "Minor" is not a decision.

## Approval

An approval covers the version that was shown, not the next one. A fault found after approval goes through the same loop on a copy: cause, correction, board, new approval. Back up the approved files before replacing them.

Show the user the images with their paths, the measured ratios, and the open differences in plain words. Ask one question: approve, correct, or change direction. Record the answer with its date. Silence or a new request about something else is not approval.
