# Asset Contract

Copy this into `docs/ASSET_CONTRACT.md` and replace every value. The contract is checked by a script, so write only what a script can read.

## 1. Space

| Item | Value | Note |
|---|---|---|
| Unit | 1 unit = 1 m | real sizes, in both programs |
| Up | `Z` in Blender, `Y` in the engine | the glTF exporter converts it |
| Front | `-Y` in Blender = `+Z` in glTF, **or** `+Y` in Blender = `-Z` in glTF | choose one for the whole project |
| Origin | ground, between the feet | accessories: the joint they hang from |

The front axis causes most integration errors. glTF expects `+Z`, while Godot's `look_at` and Bevy's `forward` use `-Z`. Model towards `+Y` when the project wants `-Z`, and pass the same value to `render_previews(front="+Y")`.

## 2. Measured references

| Measure | Written on the sheet | Measured on the image | Contract |
|---|---|---|---|
| Height to the ear tips | | | |
| Nose to rump | | | |
| Nose to tail tip | | | |

Measure in pixels, scale by the one dimension you trust, and record which reference decides shape, which decides colour and which is only mood.

## 3. Names

| Prefix | Use |
|---|---|
| `SK_` | skinned character file |
| `SM_` | rigid mesh, including accessories |
| `M_`, `T_` | material, texture with suffix `_Albedo`, `_ORM`, `_Normal` |

## 4. Character

- **Topology**: version number, vertex count, and a hash of the face list. A variant with another hash is rejected.
- **Skeleton**: the closed list of bones with parent. Left and right use `.L` and `.R` in Blender. Record what they become in the engine, because some importers replace the dot.
- **Limb chains**: which bones form each leg for IK, with a slight bend at rest so the solver knows the direction.
- **Shape keys**: the closed list, with range and meaning. Mark which ones may be active together.
- **Growth stages**: for each stage, the shape key value, the joint table, the overall scale, and the collider.
- **Clips**: name, length, loop or not, and whether the root moves.
- **Materials**: closed list, one line each.

## 5. Budgets

| Asset | Triangles | Bones | Textures |
|---|---|---|---|
| Hero | | | |
| Crowd enemy | | | |
| Prop | | | |

A shell-fur coat draws the body once per layer, so the triangle budget of a furry hero is the body multiplied by the layers.

## 6. Check script

`tools/blender/check_contract.py` or a test in the engine opens the exported GLB and compares:

- extensions the engine cannot read (list in the engine skill);
- size of the bounding box within 2 % of the contract;
- names and parents of the bones, names of the shape keys and materials;
- triangles, and at most four weights per vertex that add up to 1;
- every texture present, square, and with the declared size.

It prints one line per failure and returns an error code. It runs before the previews are reviewed: nobody should look at an asset that breaks the contract.
