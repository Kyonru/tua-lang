---
icon: lucide/list
---

# Scene3D options and results

Use these record names to look up arguments and return values in the
[API reference](../reference.md). A question mark on a field name means it can
be omitted. `{ Type }` is a one-based array. RGB and RGBA channels run from
zero to one. Position and velocity use world axes; Y points up. Rotations in
runtime poses use radians. Authored level placements report heading in degrees.

## Find an options or result type

<div class="grid cards" markdown>

-   **[World and placement records](world.md)**

    ---

    - <span id="scenefoliagespec"></span>[SceneFoliageSpec](world.md#scenefoliagespec)
    - <span id="scenegroundband"></span>[SceneGroundBand](world.md#scenegroundband)
    - <span id="scenegroundspeckle"></span>[SceneGroundSpeckle](world.md#scenegroundspeckle)
    - <span id="scenegroundstyle"></span>[SceneGroundStyle](world.md#scenegroundstyle)
    - <span id="sceneheightgrid"></span>[SceneHeightGrid](world.md#sceneheightgrid)
    - <span id="sceneheightmapsettings"></span>[SceneHeightmapSettings](world.md#sceneheightmapsettings)
    - <span id="sceneheightraster"></span>[SceneHeightRaster](world.md#sceneheightraster)
    - <span id="scenepaintstyle"></span>[ScenePaintStyle](world.md#scenepaintstyle)
    - <span id="sceneplacementtransform"></span>[ScenePlacementTransform](world.md#sceneplacementtransform)
    - <span id="sceneplaneplacement"></span>[ScenePlanePlacement](world.md#sceneplaneplacement)
    - <span id="scenepoint"></span>[ScenePoint](world.md#scenepoint)
    - <span id="scenerampmaterial"></span>[SceneRampMaterial](world.md#scenerampmaterial)
    - <span id="scenesolidplacement"></span>[SceneSolidPlacement](world.md#scenesolidplacement)
    - <span id="sceneterrace"></span>[SceneTerrace](world.md#sceneterrace)
    - <span id="scenewaterimpulse"></span>[SceneWaterImpulse](world.md#scenewaterimpulse)
    - <span id="scenewatershore"></span>[SceneWaterShore](world.md#scenewatershore)
    - <span id="scenewatersize"></span>[SceneWaterSize](world.md#scenewatersize)
    - <span id="scenewaterspec"></span>[SceneWaterSpec](world.md#scenewaterspec)
    - <span id="scenewaterwaves"></span>[SceneWaterWaves](world.md#scenewaterwaves)
    - <span id="scenewaterwind"></span>[SceneWaterWind](world.md#scenewaterwind)
    - <span id="sceneworldoptions"></span>[SceneWorldOptions](world.md#sceneworldoptions)

-   **[Movement and collision records](queries.md)**

    ---

    - <span id="scenecapsule"></span>[SceneCapsule](queries.md#scenecapsule)
    - <span id="scenecapsulecontact"></span>[SceneCapsuleContact](queries.md#scenecapsulecontact)
    - <span id="scenecapsulemotion"></span>[SceneCapsuleMotion](queries.md#scenecapsulemotion)
    - <span id="scenecapsulesupport"></span>[SceneCapsuleSupport](queries.md#scenecapsulesupport)
    - <span id="scenecharacterspec"></span>[SceneCharacterSpec](queries.md#scenecharacterspec)
    - <span id="scenecollisionplacement"></span>[SceneCollisionPlacement](queries.md#scenecollisionplacement)
    - <span id="scenegroundfollow"></span>[SceneGroundFollow](queries.md#scenegroundfollow)
    - <span id="scenehit"></span>[SceneHit](queries.md#scenehit)
    - <span id="scenequeryfilter"></span>[SceneQueryFilter](queries.md#scenequeryfilter)
    - <span id="sceneray"></span>[SceneRay](queries.md#sceneray)
    - <span id="scenesegmenthit"></span>[SceneSegmentHit](queries.md#scenesegmenthit)

-   **[Camera, material and particle records](rendering.md)**

    ---

    - <span id="scenedaylightmaterial"></span>[SceneDaylightMaterial](rendering.md#scenedaylightmaterial)
    - <span id="scenedepthoffield"></span>[SceneDepthOfField](rendering.md#scenedepthoffield)
    - <span id="sceneemitteroptions"></span>[SceneEmitterOptions](rendering.md#sceneemitteroptions)
    - <span id="scenefogprofile"></span>[SceneFogProfile](rendering.md#scenefogprofile)
    - <span id="scenelinestyle"></span>[SceneLineStyle](rendering.md#scenelinestyle)
    - <span id="scenematerial"></span>[SceneMaterial](rendering.md#scenematerial)
    - <span id="sceneorthooptions"></span>[SceneOrthoOptions](rendering.md#sceneorthooptions)
    - <span id="sceneparticlefieldoptions"></span>[SceneParticleFieldOptions](rendering.md#sceneparticlefieldoptions)
    - <span id="sceneparticlelayer"></span>[SceneParticleLayer](rendering.md#sceneparticlelayer)
    - <span id="sceneperspectiveoptions"></span>[ScenePerspectiveOptions](rendering.md#sceneperspectiveoptions)
    - <span id="scenepointlight"></span>[ScenePointLight](rendering.md#scenepointlight)
    - <span id="sceneprojection"></span>[SceneProjection](rendering.md#sceneprojection)
    - <span id="sceneshadowsettings"></span>[SceneShadowSettings](rendering.md#sceneshadowsettings)
    - <span id="scenetiltshift"></span>[SceneTiltShift](rendering.md#scenetiltshift)

-   **[Sprites, meshes and model records](models.md)**

    ---

    - <span id="scenebillboardplacement"></span>[SceneBillboardPlacement](models.md#scenebillboardplacement)
    - <span id="scenebillboardstyle"></span>[SceneBillboardStyle](models.md#scenebillboardstyle)
    - <span id="scenebillboardsway"></span>[SceneBillboardSway](models.md#scenebillboardsway)
    - <span id="scenedirectionallayout"></span>[SceneDirectionalLayout](models.md#scenedirectionallayout)
    - <span id="scenedirectionalrow"></span>[SceneDirectionalRow](models.md#scenedirectionalrow)
    - <span id="scenemeshpose"></span>[SceneMeshPose](models.md#scenemeshpose)
    - <span id="scenemeshvertex"></span>[SceneMeshVertex](models.md#scenemeshvertex)
    - <span id="scenemodelasset"></span>[SceneModelAsset](models.md#scenemodelasset)
    - <span id="scenemodelbounds"></span>[SceneModelBounds](models.md#scenemodelbounds)
    - <span id="scenemodelbox"></span>[SceneModelBox](models.md#scenemodelbox)
    - <span id="scenemodelpart"></span>[SceneModelPart](models.md#scenemodelpart)
    - <span id="scenestacklayout"></span>[SceneStackLayout](models.md#scenestacklayout)
    - <span id="scenestackpose"></span>[SceneStackPose](models.md#scenestackpose)
    - <span id="scenestacksize"></span>[SceneStackSize](models.md#scenestacksize)

</div>

## Aliases

| Name | Definition | Use |
| --- | --- | --- |
| `SceneRayDistance` | `number` | Inclusive maximum distance in world units. Zero tests the ray origin. |
| `SceneParticleValue` | `number\|{min:number,max:number}` | Constant or uniformly sampled range. |
| `SceneHeightSampler` | `fun(worldX: number, worldZ: number): number` | Called at world X/Z; returns height in world units. |

## Opaque handles

| Handle | Where to use it |
| --- | --- |
| `SceneInstance` | Compare query hits by identity, pass to a filter or remove from its owning world. |
| `SceneStackAsset` | Pass to `frame:stack` with each placement’s pose and dimensions. |
| `SceneDirectionalAsset` | Pass to `frame:directional` with the actor heading. |
| `SceneFoliageMaterial` | Reuse for foliage meshes or as a daylight material’s foliage field. |
