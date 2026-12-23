# Unreal Engine 5.x Reference

Detail for the `GAM-04` controls of `desktop-game-dev`. **Preventive baseline, not run**: no Unreal project was audited and the engine was not available. The rules carry over failures measured in the web and Bevy work, plus the official documentation for 5.9. Test each setting in your own version before relying on it, and record what differs.

The code blocks were not run in the editor. The Python file was only checked for syntax and exercised against a stand-in for the `unreal` module.

## Contents

1. Choosing the light path
2. Exposure and colour
3. Lumen-ready geometry
4. Shadows and contact
5. Materials
6. Nanite and instancing
7. GLB route from Blender
8. Code structure and ticking
9. Physics
10. Camera
11. Settings file
12. Checklist

## 1. Choosing the light path

| Target | Indirect light | Notes |
|---|---|---|
| Card with hardware ray tracing, or strong Shader Model 6 card | Lumen for GI and reflections | one `DirectionalLight` and one `SkyLight` with an HDRI |
| Mid-range card at 60 fps | Lumen with software tracing at lower scalability, measured first | needs mesh distance fields |
| Low-end or static interior | baked lighting or `SkyLight` with HDRI and distance field occlusion | do not run it together with Lumen |

The `SkyLight` is the only fill. There is no second dim directional light and no emissive ceiling to "lift the shadows". The HDRI has a horizon and bright panels.

Light ratio: place a horizontal matte grey card, fix the exposure, and read the pixel in sun and in shadow with the Pixel Inspector, in scene colour before tone mapping. By day the sun side is at least 3 times brighter.

## 2. Exposure and colour

- One unbound `PostProcessVolume` owns exposure, bloom and grading. Other volumes only make local, documented changes.
- Automatic exposure is the default and moves every image towards middle grey, which hides a flat scene and makes measurements useless. Use `Manual`, or keep the histogram method with a narrow minimum and maximum EV100 recorded per area.
- Epic recommends configuring Local Exposure when Lumen is used, because interiors with bright windows exceed one exposure. Adjust it after the light ratio is right.
- The filmic tone mapper already follows ACES. Do not add another tone curve in a post-process material or a contrast LUT that repeats it. Film settings are chosen once for the project, and artistic changes use the grading controls.
- Bloom comes last. If a scene needs strong bloom to look alive, the light is wrong.

## 3. Lumen-ready geometry

These limits decide how rooms are modelled, so fix them before the first level:

- Walls are at least 10 cm thick. Thinner walls leak light.
- Walls, floors and ceilings are separate modular meshes. A whole room in one mesh gets poor surface cache coverage.
- Check the Lumen Surface Cache view. Pink areas have no coverage: split the mesh, or raise `Max Lumen Mesh Cards` for that asset.
- Software tracing needs `Generate Mesh Distance Fields`, and it does not follow World Position Offset. Large animated surfaces need another solution.
- Small bright emissive parts give noisy light. Pair them with a real light.

## 4. Shadows and contact

- Virtual Shadow Maps are the default in new projects and are designed for Nanite geometry. A project without Nanite should measure them against conventional shadow maps.
- With Virtual Shadow Maps, Epic does not recommend the screen-space `Contact Shadow Length`: the maps already give sharp contact. Use it with conventional shadow maps, or for objects kept out of the maps.
- Give each light a real size: `Source Angle` on the sun and `Source Radius` on lamps. Lamps start at zero, which gives hard, artificial shadows.
- Objects that move all the time invalidate cached shadow pages. Animated foliage is the usual cause of an unexplained shadow cost.

## 5. Materials

- A few master materials (`M_`) and many instances (`MI_`): opaque, coated, cloth, foliage, glass. A new prop gets an instance, not a new graph.
- Each static switch multiplies shader variants. Prefer parameters.
- Roughness comes from a texture with a visible range, and albedo drifts in hue. Constant roughness looks like plastic under any light.
- Coated finishes: check whether **Substrate** is on. New projects since 5.7 have it, upgraded projects keep the older path. Without Substrate, use the Clear Coat shading model. With it, use the clear coat node or a layered slab. A converted material renders black in a project without Substrate, and the conversion cannot be undone, so decide once for the whole project.
- After import, check that the coat of a varnished GLB arrived. Epic's page lists the glTF extensions of the exporter, not those of the importer.

## 6. Nanite and instancing

- Nanite suits dense static meshes and modular architecture. Leave it off where the documentation advises, such as sky spheres, and measure masked foliage.
- `InstancedStaticMeshComponent` is the default for repeated pieces, and the right choice for Nanite. `HierarchicalInstancedStaticMeshComponent` helps with thousands of static, non-Nanite instances.
- Crowds use instances with per-instance custom data for phase and tint, and a vertex animation texture. Hundreds of `Character` actors are not a crowd system. Vertex animation uses World Position Offset, so check shadow cost and Lumen as described above.
- Collision for dense or scanned meshes is built from simple shapes. Avoid `Use Complex Collision As Simple` on them.

## 7. GLB route from Blender

`blender_polish.py` needs no change: Interchange reads `.glb`, so no `.fbx` export was added. Ship the plain, uncompressed GLB. Support for meshopt and Draco in the importer is not documented.

glTF uses metres and Unreal centimetres. The script prints each imported size in metres, so a wrong scale is visible at once.

`Tools/import_assets.py`:

```python
"""Import every GLB of a folder through Interchange, without dialogs.

UnrealEditor-Cmd.exe <project.uproject> -run=pythonscript -script="<path>/import_assets.py <glb folder>"
"""
import pathlib
import sys

import unreal

DESTINATION = "/Game/Generated"


def import_glb(path):
    manager = unreal.InterchangeManager.get_interchange_manager_scripted()
    source = unreal.InterchangeManager.create_source_data(str(path))
    if not manager.can_translate_source_data(source):
        return []
    options = unreal.ImportAssetParameters(is_automated=True, replace_existing=True)
    return list(manager.import_asset(f"{DESTINATION}/{path.stem}", source, options) or [])


def main(folder):
    files = sorted(pathlib.Path(folder).glob("*.glb"))
    failed = []
    for path in files:
        meshes = [asset for asset in import_glb(path) if isinstance(asset, unreal.StaticMesh)]
        if not meshes:
            failed.append(path.name)
        for mesh in meshes:
            box = mesh.get_bounding_box()
            size = [(getattr(box.max, axis) - getattr(box.min, axis)) / 100.0 for axis in "xyz"]
            unreal.log(f"{path.name}: {mesh.get_name()} {size[0]:.2f} x {size[1]:.2f} x {size[2]:.2f} m")
    unreal.EditorAssetLibrary.save_directory(DESTINATION)
    unreal.log(f"import_assets: {len(files)} files, {len(failed)} failed {failed}")
    if failed or not files:
        raise RuntimeError("import_assets failed")


main(sys.argv[1])
```

It overwrites assets with the same name under `DESTINATION`, so keep that folder for generated content only. Judge the result by the `import_assets:` line in the log, not only by the exit code. The project needs the Python Editor Script plugin. Then assign material instances: imported materials are placeholders.

## 8. Code structure and ticking

- C++ owns rules, state and systems. Blueprints compose them, assign assets and handle presentation. Tuning values live in `DataAsset`s, so changing a number touches neither code nor graphs.
- Actors do not tick by default. Use events, timers or one manager that updates many agents. Dozens of Blueprints with work in `Event Tick` cost more than the same loop in one C++ system.
- Hard references in a Blueprint load everything they name. Use soft references for optional content.

```cpp
// Not compiled here. One actor updates the whole crowd; no agent has its own Tick.
UCLASS(BlueprintType)
class UHordeDefinition : public UDataAsset
{
    GENERATED_BODY()
public:
    UPROPERTY(EditDefaultsOnly) TSoftObjectPtr<UStaticMesh> Mesh;
    UPROPERTY(EditDefaultsOnly, meta = (ClampMin = "0")) float Speed = 120.f;
};

AHordeManager::AHordeManager()
{
    PrimaryActorTick.bCanEverTick = false; // Advance() runs from a timer or the simulation step
    Instances = CreateDefaultSubobject<UInstancedStaticMeshComponent>(TEXT("Instances"));
    Instances->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Instances->NumCustomDataFloats = 2; // gait phase and tint
    RootComponent = Instances;
}

void AHordeManager::Advance(float StepSeconds)
{
    MoveAgents(StepSeconds); // spatial hash, no physics bodies
    Instances->BatchUpdateInstancesTransforms(0, Transforms, true, true, false);
}
```

## 9. Physics

- Sub-stepping splits a variable frame into smaller steps. It improves stability. It is **not** a fixed clock and gives no determinism, so rules that need the same result at every frame rate accumulate time in their own fixed step.
- Set `Max Substep Delta Time` and `Max Substeps` together: their product is the longest frame that is simulated at the intended step size.
- Collision events arrive after the last sub-step, and several can arrive for one contact. Make damage and sound ignore repeats.
- The async physics tick is another design. Do not enable it and sub-stepping together without testing both in your version.

## 10. Camera

Use `CineCameraComponent` where depth of field matters: sensor, focal length and aperture give a physical result. During play keep the blur slight and the subject in focus. A gameplay camera needs collision with walls and a camera cut flag on teleports, or temporal effects smear.

## 11. Settings file

Starting point for `Config/DefaultEngine.ini`. Set the values in Project Settings and compare the file, because names can change between versions.

```ini
[/Script/Engine.RendererSettings]
r.DynamicGlobalIlluminationMethod=1
r.ReflectionMethod=1
r.GenerateMeshDistanceFields=True
r.Shadow.Virtual.Enable=1

[/Script/Engine.PhysicsSettings]
bSubstepping=True
MaxSubstepDeltaTime=0.016667
MaxSubsteps=4
```

## 12. Checklist

- [ ] The engine version, the light path and the Substrate state are written in the project's documentation.
- [ ] Exposure is manual or bounded, and the grey card ratio is 3 or more by day.
- [ ] The Lumen Surface Cache view shows no pink on large surfaces.
- [ ] Imported sizes in metres match Blender, and a varnished asset still has its coat.
- [ ] New props use instances of existing master materials.
- [ ] Crowds and repeated props appear as instances in `stat scenerendering`.
- [ ] No Blueprint does heavy work in `Event Tick`.
- [ ] Gameplay results match at 30 and 144 frames per second where rules require it.
- [ ] Frame time per tier comes from a packaged Test build, with `stat gpu` or Unreal Insights, on named hardware.

Official documentation: [Lumen](https://dev.epicgames.com/documentation/unreal-engine/lumen-technical-details-in-unreal-engine), [Virtual Shadow Maps](https://dev.epicgames.com/documentation/unreal-engine/virtual-shadow-maps-in-unreal-engine), [exposure](https://dev.epicgames.com/documentation/unreal-engine/auto-exposure-in-unreal-engine), [tone mapping](https://dev.epicgames.com/documentation/unreal-engine/color-grading-and-the-filmic-tonemapper-in-unreal-engine), [Substrate](https://dev.epicgames.com/documentation/unreal-engine/overview-of-substrate-materials-in-unreal-engine), [Nanite](https://dev.epicgames.com/documentation/unreal-engine/nanite-virtualized-geometry-in-unreal-engine), [instancing](https://dev.epicgames.com/documentation/unreal-engine/instanced-static-mesh-component-in-unreal-engine), [Interchange](https://dev.epicgames.com/documentation/unreal-engine/importing-assets-using-interchange-in-unreal-engine), [Python](https://dev.epicgames.com/documentation/unreal-engine/scripting-the-unreal-editor-using-python), [sub-stepping](https://dev.epicgames.com/documentation/unreal-engine/physics-substepping-in-unreal-engine).
