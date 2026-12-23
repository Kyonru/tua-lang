---
icon: lucide/list
---

# Scene3D options and results

Use these record names to look up arguments and return values in the
[API reference](reference.md). A question mark on a field name means it can
be omitted. `{ Type }` is a one-based array. RGB and RGBA channels run from
zero to one. Position and velocity use world axes; Y points up. Rotations in
runtime poses use radians. Authored level placements report heading in degrees.

## Find an options or result type

<div class="grid cards" markdown>

-   **[World and placement records](records/world.md)**

    ---

    - <span id="scenefoliagespec"></span>[SceneFoliageSpec](records/world.md#scenefoliagespec)
    - <span id="scenegroundband"></span>[SceneGroundBand](records/world.md#scenegroundband)
    - <span id="scenegroundspeckle"></span>[SceneGroundSpeckle](records/world.md#scenegroundspeckle)
    - <span id="scenegroundstyle"></span>[SceneGroundStyle](records/world.md#scenegroundstyle)
    - <span id="sceneheightgrid"></span>[SceneHeightGrid](records/world.md#sceneheightgrid)
    - <span id="sceneheightmapsettings"></span>[SceneHeightmapSettings](records/world.md#sceneheightmapsettings)
    - <span id="sceneheightraster"></span>[SceneHeightRaster](records/world.md#sceneheightraster)
    - <span id="scenepaintstyle"></span>[ScenePaintStyle](records/world.md#scenepaintstyle)
    - <span id="sceneplacementtransform"></span>[ScenePlacementTransform](records/world.md#sceneplacementtransform)
    - <span id="sceneplaneplacement"></span>[ScenePlanePlacement](records/world.md#sceneplaneplacement)
    - <span id="scenepoint"></span>[ScenePoint](records/world.md#scenepoint)
    - <span id="scenerampmaterial"></span>[SceneRampMaterial](records/world.md#scenerampmaterial)
    - <span id="scenesolidplacement"></span>[SceneSolidPlacement](records/world.md#scenesolidplacement)
    - <span id="sceneterrace"></span>[SceneTerrace](records/world.md#sceneterrace)
    - <span id="scenewaterimpulse"></span>[SceneWaterImpulse](records/world.md#scenewaterimpulse)
    - <span id="scenewatershore"></span>[SceneWaterShore](records/world.md#scenewatershore)
    - <span id="scenewatersize"></span>[SceneWaterSize](records/world.md#scenewatersize)
    - <span id="scenewaterspec"></span>[SceneWaterSpec](records/world.md#scenewaterspec)
    - <span id="scenewaterwaves"></span>[SceneWaterWaves](records/world.md#scenewaterwaves)
    - <span id="scenewaterwind"></span>[SceneWaterWind](records/world.md#scenewaterwind)
    - <span id="sceneworldoptions"></span>[SceneWorldOptions](records/world.md#sceneworldoptions)

-   **[Movement and collision records](records/queries.md)**

    ---

    - <span id="scenecapsule"></span>[SceneCapsule](records/queries.md#scenecapsule)
    - <span id="scenecapsulecontact"></span>[SceneCapsuleContact](records/queries.md#scenecapsulecontact)
    - <span id="scenecapsulemotion"></span>[SceneCapsuleMotion](records/queries.md#scenecapsulemotion)
    - <span id="scenecapsulesupport"></span>[SceneCapsuleSupport](records/queries.md#scenecapsulesupport)
    - <span id="scenecharacterspec"></span>[SceneCharacterSpec](records/queries.md#scenecharacterspec)
    - <span id="scenecollisionplacement"></span>[SceneCollisionPlacement](records/queries.md#scenecollisionplacement)
    - <span id="scenegroundfollow"></span>[SceneGroundFollow](records/queries.md#scenegroundfollow)
    - <span id="scenehit"></span>[SceneHit](records/queries.md#scenehit)
    - <span id="scenequeryfilter"></span>[SceneQueryFilter](records/queries.md#scenequeryfilter)
    - <span id="sceneray"></span>[SceneRay](records/queries.md#sceneray)
    - <span id="scenesegmenthit"></span>[SceneSegmentHit](records/queries.md#scenesegmenthit)

-   **[Camera, material and particle records](records/rendering.md)**

    ---

    - <span id="scenedaylightmaterial"></span>[SceneDaylightMaterial](records/rendering.md#scenedaylightmaterial)
    - <span id="scenedepthoffield"></span>[SceneDepthOfField](records/rendering.md#scenedepthoffield)
    - <span id="sceneemitteroptions"></span>[SceneEmitterOptions](records/rendering.md#sceneemitteroptions)
    - <span id="scenefogprofile"></span>[SceneFogProfile](records/rendering.md#scenefogprofile)
    - <span id="scenelinestyle"></span>[SceneLineStyle](records/rendering.md#scenelinestyle)
    - <span id="scenematerial"></span>[SceneMaterial](records/rendering.md#scenematerial)
    - <span id="sceneorthooptions"></span>[SceneOrthoOptions](records/rendering.md#sceneorthooptions)
    - <span id="sceneparticlefieldoptions"></span>[SceneParticleFieldOptions](records/rendering.md#sceneparticlefieldoptions)
    - <span id="sceneparticlelayer"></span>[SceneParticleLayer](records/rendering.md#sceneparticlelayer)
    - <span id="sceneperspectiveoptions"></span>[ScenePerspectiveOptions](records/rendering.md#sceneperspectiveoptions)
    - <span id="scenepointlight"></span>[ScenePointLight](records/rendering.md#scenepointlight)
    - <span id="sceneprojection"></span>[SceneProjection](records/rendering.md#sceneprojection)
    - <span id="sceneshadowsettings"></span>[SceneShadowSettings](records/rendering.md#sceneshadowsettings)
    - <span id="scenetiltshift"></span>[SceneTiltShift](records/rendering.md#scenetiltshift)

-   **[Sprites, meshes and model records](records/models.md)**

    ---

    - <span id="scenebillboardplacement"></span>[SceneBillboardPlacement](records/models.md#scenebillboardplacement)
    - <span id="scenebillboardstyle"></span>[SceneBillboardStyle](records/models.md#scenebillboardstyle)
    - <span id="scenebillboardsway"></span>[SceneBillboardSway](records/models.md#scenebillboardsway)
    - <span id="scenedirectionallayout"></span>[SceneDirectionalLayout](records/models.md#scenedirectionallayout)
    - <span id="scenedirectionalrow"></span>[SceneDirectionalRow](records/models.md#scenedirectionalrow)
    - <span id="scenemeshpose"></span>[SceneMeshPose](records/models.md#scenemeshpose)
    - <span id="scenemeshvertex"></span>[SceneMeshVertex](records/models.md#scenemeshvertex)
    - <span id="scenemodelasset"></span>[SceneModelAsset](records/models.md#scenemodelasset)
    - <span id="scenemodelbounds"></span>[SceneModelBounds](records/models.md#scenemodelbounds)
    - <span id="scenemodelbox"></span>[SceneModelBox](records/models.md#scenemodelbox)
    - <span id="scenemodelpart"></span>[SceneModelPart](records/models.md#scenemodelpart)
    - <span id="scenestacklayout"></span>[SceneStackLayout](records/models.md#scenestacklayout)
    - <span id="scenestackpose"></span>[SceneStackPose](records/models.md#scenestackpose)
    - <span id="scenestacksize"></span>[SceneStackSize](records/models.md#scenestacksize)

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
