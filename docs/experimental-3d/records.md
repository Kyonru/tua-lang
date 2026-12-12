---
icon: lucide/list
---

# Scene3D options and results

Use these record names to look up arguments and return values in the
[API reference](reference.md). A question mark on a field name means it can
be omitted. `{ Type }` is a one-based array. RGB and RGBA channels run from
zero to one. Position and velocity use world axes; Y points up. Rotations in
runtime poses use radians. Authored level placements report heading in degrees.

## SceneBillboardPlacement

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | feet in world space |
| `height` | `number` | positive world height |
| `yaw?` | `number` | Fixed heading in radians around world Y. Omit to face the camera. |

## SceneBillboardStyle

| Field | Type | Meaning |
| --- | --- | --- |
| `tipOffset?` | `ScenePoint` | world displacement of the top edge; feet stay fixed |
| `material?` | `SceneMaterial` | Appearance applied to this placement or part. |
| `height` | `number` | positive height in world units |
| `anchor?` | `"feet"\|"center"` | Bottom center by default; center anchors impacts at their midpoint. |
| `facing?` | `"camera"\|"upright"` | Select the orientation of the artwork. |

## SceneBillboardSway

| Field | Type | Meaning |
| --- | --- | --- |
| `x` | `number` | maximum X tip displacement per unit of height |
| `z` | `number` | maximum Z tip displacement per unit of height |
| `phase` | `number` | wave phase in radians |
| `waveX` | `number` | phase advance per world X unit |
| `waveZ` | `number` | phase advance per world Z unit |

## SceneCapsule

| Field | Type | Meaning |
| --- | --- | --- |
| `feet` | `ScenePoint` | bottom of the upright capsule in world units |
| `radius` | `number` | Positive radius in world units. |
| `height` | `number` | full height including both rounded ends |

## SceneCapsuleContact

| Field | Type | Meaning |
| --- | --- | --- |
| `instance` | `SceneInstance` | Identity of the placement that was hit. |
| `sensor` | `boolean` | true for a sensor contact |
| `owner?` | `any` | game identity supplied at placement |
| `layer` | `string` | collision layer name |
| `fraction` | `number` | time of first blocking contact in [0,1] |
| `normal` | `ScenePoint` | outward unit normal |
| `penetration` | `number` | minimum separation distance for an embedded start |

## SceneCapsuleMotion

| Field | Type | Meaning |
| --- | --- | --- |
| `support?` | `SceneCapsuleSupport` | support selected by ground following |
| `stepped` | `boolean` | traversed a raised step |
| `feet` | `ScenePoint` | final feet in world coordinates |
| `displacement` | `ScenePoint` | actual travel including initial separation |
| `contacts` | `{ SceneCapsuleContact }` | contacts in resolution order |
| `exhausted` | `boolean` | contact budget ended with unresolved motion or penetration |

## SceneCapsuleSupport

| Field | Type | Meaning |
| --- | --- | --- |
| `instance` | `SceneInstance` | Identity of the placement that was hit. |
| `sensor` | `boolean` | Whether the placement acts as a nonblocking sensor. |
| `owner?` | `any` | Game identity shared by related placements. |
| `layer` | `string` | Collision layer, default "default". |
| `gap` | `number` | downward travel of the feet to first support |
| `point` | `ScenePoint` | world-space surface contact |
| `normal` | `ScenePoint` | outward unit normal |

## SceneCharacterSpec

| Field | Type | Meaning |
| --- | --- | --- |
| `feet` | `ScenePoint` | World-space bottom of the upright capsule. |
| `radius` | `number` | Positive radius in world units. |
| `height` | `number` | Full vertical extent in world units. |
| `stepHeight?` | `number` | Maximum grounded step rise; defaults to zero. |
| `maxDrop?` | `number` | Maximum downward ground-follow correction; defaults to zero. |
| `maxSlopeAngle?` | `number` | Walkable slope from horizontal in radians; defaults to π/4. |
| `owner?` | `any` | Game identity shared by related placements. |
| `layer?` | `string` | Collision layer, default "default". |
| `sensor?` | `boolean` | Whether the placement acts as a nonblocking sensor. |

## SceneCollisionPlacement

| Field | Type | Meaning |
| --- | --- | --- |
| `sensor?` | `boolean` | query as a nonblocking sensor, defaults to false |
| `visible?` | `boolean` | draw this placement, defaults to true |
| `collision?` | `boolean` | include this placement in spatial queries, defaults to true |
| `layer?` | `string` | collision layer name, defaults to "default" |
| `owner?` | `any` | opaque game identity shared by related placements |

## SceneDaylightMaterial

| Field | Type | Meaning |
| --- | --- | --- |
| `ramp?` | `Image` | painted diffuse gradient |
| `bias?` | `number` | offset along the diffuse ramp |
| `foliage?` | `SceneFoliageMaterial` | camera-facing cutout renderer |
| `grass?` | `boolean` | weight wind by the mesh vertical UV |
| `windStrength?` | `number` | Amount of vertex displacement. |
| `windSpeed?` | `number` | Animation speed multiplier. |
| `alphaCutoff?` | `number` | Minimum coverage for a texel to survive the cutout. |
| `rim?` | `{ number }` | enable, size, light alignment, softness |
| `rimColor?` | `{ number }` | RGB |
| `specular?` | `{ number }` | enable, size, softness |
| `specularColor?` | `{ number }` | RGB |
| `castShadow?` | `boolean` | defaults to true for opaque parts and foliage |

## SceneDirectionalLayout

| Field | Type | Meaning |
| --- | --- | --- |
| `directions?` | `number` | equally spaced directions in a single-row atlas |
| `rows?` | `{ SceneDirectionalRow }` | atlas rows in increasing order of elevation |
| `columns?` | `number` | atlas columns, defaults to the largest direction count |

## SceneDirectionalRow

| Field | Type | Meaning |
| --- | --- | --- |
| `elevation` | `number` | viewing elevation in radians from -pi/2 to pi/2 |
| `directions` | `number` | horizontal frames starting in column one |
| `rotate?` | `boolean` | rotate a single camera-facing view with projected heading |

## SceneEmitterOptions

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | World-space origin. |
| `rate` | `number` | Emissions per second |
| `normal?` | `ScenePoint` | Defaults to +Y |
| `extent?` | `ScenePoint` | Axis-aligned spawn box half extents |

## SceneFogProfile

| Field | Type | Meaning |
| --- | --- | --- |
| `distanceMode?` | `"forward"\|"ground"` | palette distance along the view or across the XZ plane |
| `density?` | `number` | optical extinction per world unit at ground level |
| `heightFalloff?` | `number` | exponential density decay per unit above world Y zero |
| `visibilityRange?` | `number` | fade scene coverage over the last quarter of this eye distance |
| `startDepth` | `number` | distance in world units |
| `endDepth` | `number` | distance in world units |
| `middleDepth?` | `number` | defaults to halfway between startDepth and endDepth |
| `intensity?` | `number` | multiplier for stop opacity in [0,1], defaults to one |
| `near` | `{ number }` | RGBA at startDepth |
| `middle` | `{ number }` | RGBA at middleDepth |
| `far` | `{ number }` | RGBA at and beyond endDepth |

## SceneFoliageSpec

Defaults to fixed facing, alpha cutoff 0.5, card size 1 and wind strength 0. Supply a fill texture to enable fill modulation.

| Field | Type | Meaning |
| --- | --- | --- |
| `shape` | `Image\|Canvas` | alpha mask |
| `ramp` | `Image\|Canvas` | horizontal lighting gradient |
| `facing?` | `"fixed"\|"leaf"\|"object"` | Select the orientation of the artwork. |
| `fill?` | `Image\|Canvas` | Optional image modulating the foliage lighting ramp. |
| `fillAmount?` | `number` | Fill contribution from 0 to 1. |
| `fillScale?` | `number` | Texture scale of the fill pattern. |
| `alphaCutoff?` | `number` | Minimum coverage for a texel to survive the cutout. |
| `cardSize?` | `number` | Leaf size or object-facing multiplier; defaults to 1. |
| `normalOffset?` | `number` | Offset along the normal, in local units. |
| `lightDirection?` | `ScenePoint` | Direction toward the light in world space. |
| `windDirection?` | `ScenePoint` | Direction of wind displacement. |
| `windStrength?` | `number` | Amount of vertex displacement. |
| `windSpeed?` | `number` | Animation speed multiplier. |
| `rimColor?` | `{ number }` | RGBA, alpha controls rim strength |
| `rimPower?` | `number` | Exponent shaping the rim highlight. |
| `rimStart?` | `number` | Threshold where the rim begins. |
| `flipV?` | `boolean` | bottom-origin source UVs |

## SceneGroundFollow

| Field | Type | Meaning |
| --- | --- | --- |
| `maxDrop` | `number` | maximum downward correction after movement |
| `stepHeight?` | `number` | maximum rise for a grounded horizontal move, defaults to zero |
| `maxSlopeAngle?` | `number` | maximum walkable slope in radians, defaults to pi/4 |

## SceneHeightGrid

A grid of N by M cells needs (N + 1) × (M + 1) corner heights. Column and row start at zero.

| Field | Type | Meaning |
| --- | --- | --- |
| `originX` | `number` | World X of the first grid corner. |
| `originZ` | `number` | World Z of the first grid corner. |
| `spacingX` | `number` | World units between adjacent columns. |
| `spacingZ` | `number` | World units between adjacent rows. |
| `cellsX` | `number` | Number of cells along X. |
| `cellsZ` | `number` | Number of cells along Z. |

## SceneHit

A world raycast returns nil on a miss. Starting strictly inside a solid returns
distance zero and a zero normal. Starting on a box face returns that face’s
outward normal even when pointing away. At a box edge or corner the first
touching axis in X, Y, Z order supplies the normal. Equal-distance box hits
select the first box placed.

| Field | Type | Meaning |
| --- | --- | --- |
| `instance` | `SceneInstance` | Identity of the placement that was hit. |
| `sensor` | `boolean` | true for a sensor contact |
| `owner?` | `any` | game identity supplied at placement |
| `layer` | `string` | collision layer name |
| `distance` | `number` | World distance along the normalized ray. |
| `point` | `ScenePoint` | World-space contact position. |
| `normal` | `ScenePoint` | Outward unit normal; zero for a strictly embedded ray origin. |
| `inside` | `boolean` | true only when the ray origin is strictly inside the solid |

## SceneLineStyle

| Field | Type | Meaning |
| --- | --- | --- |
| `width` | `number` | Full ribbon width in world units. |
| `color?` | `{ number }` | RGB tint in [0,1]. |
| `image?` | `Image` | Cutout texture, stretched once between the endpoints. |

## SceneMaterial

| Field | Type | Meaning |
| --- | --- | --- |
| `color?` | `{ number }` | opaque RGB channels in [0, 1] |
| `outlineWidth?` | `number` | dark face-edge width in world units |
| `ditherLevels?` | `number` | ordered color levels per channel, integer from 2 to 256 |

## SceneMeshPose

Position locates the authored pivot. Omitted rotation is zero and omitted scale is one.

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | world position of the authored pivot |
| `pitch?` | `number` | Rotation around local X in radians. |
| `yaw?` | `number` | Y-axis rotation in radians. |
| `roll?` | `number` | Z-axis rotation in radians. |
| `scale?` | `ScenePoint` | positive scale on the local axes |

## SceneMeshVertex

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | local coordinates relative to the authored pivot |
| `normal` | `ScenePoint` | local surface normal |
| `u` | `number` | Horizontal texture coordinate. |
| `v` | `number` | Vertical texture coordinate. |

## SceneModelAsset

| Field | Type | Meaning |
| --- | --- | --- |
| `parts` | `{ SceneModelPart }` | Ordered parts; material overrides use one-based indices. |

## SceneModelBounds

| Field | Type | Meaning |
| --- | --- | --- |
| `min` | `ScenePoint` | lowest indexed vertex coordinates in model space |
| `max` | `ScenePoint` | highest indexed vertex coordinates in model space |

## SceneModelBox

| Field | Type | Meaning |
| --- | --- | --- |
| `center` | `ScenePoint` | world-space center |
| `size` | `ScenePoint` | full dimensions before rotation |
| `scale?` | `ScenePoint` | optional positive multiplier on the target dimensions |
| `pitch?` | `number` | Rotation around local X in radians. |
| `yaw?` | `number` | Y-axis rotation in radians. |
| `roll?` | `number` | Z-axis rotation in radians. |

## SceneModelPart

| Field | Type | Meaning |
| --- | --- | --- |
| `mesh` | `SceneMeshAsset` | Shared geometry for this part. |
| `material?` | `SceneDaylightMaterial` | Appearance applied to this placement or part. |

## SceneOrthoOptions

| Field | Type | Meaning |
| --- | --- | --- |
| `projection` | `"orthographic"` | Select the camera projection at creation. |
| `span` | `number` | vertical viewport size in world units |

## ScenePaintStyle

| Field | Type | Meaning |
| --- | --- | --- |
| `rotation?` | `number` | Billboard rotation in radians |
| `facing?` | `"camera"\|"upright"\|"ground"` | Select the orientation of the artwork. |
| `scale?` | `number` | positive uniform scale |
| `opacity?` | `number` | from zero to one |

## SceneParticleFieldOptions

Constant velocity and acceleration act in world space. End size and color default to the initial values. The default blend is alpha; use add for glowing sparks.

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | Center in world space |
| `extent?` | `ScenePoint` | Spawn box half extents |
| `count` | `number` | Number of looping billboards |
| `lifetime` | `number` | Seconds per cycle |
| `size` | `number` | Initial diameter |
| `endSize?` | `number` | Final diameter |
| `velocity?` | `ScenePoint` | Initial world velocity |
| `acceleration?` | `ScenePoint` | Constant world acceleration |
| `angularVelocity?` | `number` | Radians per second |
| `color?` | `{ number }` | Initial RGBA |
| `endColor?` | `{ number }` | Final RGBA |
| `seed?` | `number` | Integer placement seed |
| `blendMode?` | `"alpha"\|"add"` | Defaults to alpha |
| `texture?` | `Image` | Shared billboard texture |

## SceneParticleLayer

| Field | Type | Meaning |
| --- | --- | --- |
| `rotation?` | `SceneParticleValue` | Billboard angle in radians |
| `shape?` | `"ring"\|"disk"\|"cone"` | Select the spawn distribution; defaults to ring. |
| `angle?` | `number` | Cone half-angle in radians |
| `length?` | `number` | Maximum spawn distance along a cone ray |
| `velocityLimit?` | `{speed:number,decay:number,sizeDrag: number?}` | Damp speeds above the threshold; optional size-dependent drag. |
| `collisionPlane?` | `{normal:ScenePoint,point: ScenePoint?,bounce: number?}` | World normal, optional point and restitution in [0,1]. |
| `sizeOverLife?` | `{ { number } }` | Normalized age and size multiplier keys |
| `opacityOverLife?` | `{ { number } }` | Billboard age and opacity keys |
| `art?` | `ScenePaintArt` | Camera-facing artwork, alternative to asset |
| `asset?` | `SceneModelAsset\|SceneStaticModel` | Shared particle mesh model; choose this or billboard art. |
| `count` | `number` | Particles requested per emission. |
| `lifetime` | `SceneParticleValue` | Seconds |
| `size` | `SceneParticleValue` | Starting uniform mesh scale |
| `radius?` | `SceneParticleValue` | Initial spread radius in the contact plane |
| `peakSize?` | `number` | Optional scale at one quarter of the lifetime |
| `endSize?` | `number` | Defaults to zero |
| `speed?` | `SceneParticleValue` | Launch speed along the cone ray or radially along the contact surface |
| `acceleration?` | `ScenePoint` | Constant world-space acceleration in units per second squared |
| `drag?` | `number` | Exponential velocity damping per second, default zero |
| `lift?` | `SceneParticleValue` | Speed along the contact normal |
| `offset?` | `SceneParticleValue` | Initial offset along the contact normal |

## ScenePerspectiveOptions

| Field | Type | Meaning |
| --- | --- | --- |
| `projection` | `"perspective"` | Select the camera projection at creation. |
| `fovY` | `number` | vertical field of view in radians |

## ScenePlacementTransform

| Field | Type | Meaning |
| --- | --- | --- |
| `center?` | `ScenePoint` | new world-space bounds center |
| `scale?` | `ScenePoint` | absolute positive scale on authored dimensions |
| `pitch?` | `number` | radians |
| `yaw?` | `number` | radians |
| `roll?` | `number` | radians |

## ScenePlanePlacement

| Field | Type | Meaning |
| --- | --- | --- |
| `collisionSide?` | `"both"\|"front"\|"back"` | front is local positive Y; defaults to both |
| `sensor?` | `boolean` | query as a nonblocking sensor, defaults to false |
| `visible?` | `boolean` | draw this placement, defaults to true |
| `collision?` | `boolean` | include this placement in spatial queries, defaults to true |
| `layer?` | `string` | collision layer name, defaults to "default" |
| `owner?` | `any` | opaque game identity shared by related placements |
| `center` | `ScenePoint` | World-space center of the bounds. |
| `width` | `number` | full local X extent |
| `depth` | `number` | full local Z extent |
| `material?` | `SceneMaterial` | Appearance applied to this placement or part. |
| `pitch?` | `number` | Rotation around local X in radians. |
| `yaw?` | `number` | Y-axis rotation in radians. |
| `roll?` | `number` | Z-axis rotation in radians. |
| `scale?` | `ScenePoint` | Positive multipliers along the local axes. |

## ScenePoint

| Field | Type | Meaning |
| --- | --- | --- |
| `x` | `number` | Horizontal X component. |
| `y` | `number` | Vertical component, positive upward. |
| `z` | `number` | Horizontal Z component. |

## ScenePointLight

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | World-space origin. |
| `color` | `{ number }` | Linear RGB intensity multipliers |
| `range` | `number` | Positive world-space radius |
| `intensity?` | `number` | Defaults to 1 |

## SceneProjection

| Field | Type | Meaning |
| --- | --- | --- |
| `x?` | `number` | logical screen coordinate when projectable |
| `y?` | `number` | logical screen coordinate when projectable |
| `depth` | `number` | signed forward distance |
| `visible` | `boolean` | inside viewport and clipping range |

## SceneQueryFilter

| Field | Type | Meaning |
| --- | --- | --- |
| `sensors?` | `"include"\|"only"\|"exclude"` | defaults to exclude for all spatial queries |
| `mask?` | `table<string, boolean>` | include layers mapped to true |
| `ignoreOwner?` | `any` | skip every placement with this owner |
| `ignore?` | `SceneInstance` | live instance in this world to skip |

## SceneRampMaterial

| Field | Type | Meaning |
| --- | --- | --- |
| `ramp` | `Image` | two-dimensional color lookup, X is diffuse and Y is facing |
| `lightDirection` | `ScenePoint\|"camera"` | world direction toward the light, or follow the active view |

## SceneRay

A nonzero direction is normalized by world raycasts. The maximum distance remains in world units.

| Field | Type | Meaning |
| --- | --- | --- |
| `origin` | `ScenePoint` | World-space ray start. |
| `direction` | `ScenePoint` | Nonzero world-space direction. |

## SceneSegmentHit

For a swept sphere, point gives the sphere center when it first touches.

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | `number` | caller's collider ID |
| `fraction` | `number` | first contact on the closed segment, from zero to one |
| `point` | `ScenePoint` | world-space contact |

## SceneSolidPlacement

Size is full width, height and depth. Roll around Z, pitch around X, then yaw around Y. Scale acts on the local axes before rotation.

| Field | Type | Meaning |
| --- | --- | --- |
| `sensor?` | `boolean` | query as a nonblocking sensor, defaults to false |
| `visible?` | `boolean` | draw this placement, defaults to true |
| `collision?` | `boolean` | include this placement in spatial queries, defaults to true |
| `layer?` | `string` | collision layer name, defaults to "default" |
| `owner?` | `any` | opaque game identity shared by related placements |
| `center` | `ScenePoint` | bounding-box center in world units; Y is up |
| `size` | `ScenePoint` | full extents in world units |
| `material?` | `SceneMaterial` | shared appearance copied at placement |
| `pitch?` | `number` | X rotation in radians |
| `yaw?` | `number` | Y rotation in radians |
| `roll?` | `number` | Z rotation in radians |
| `scale?` | `ScenePoint` | positive local-axis size multipliers |
| `color?` | `{ number }` | opaque RGB channels from zero to one |

## SceneStackLayout

| Field | Type | Meaning |
| --- | --- | --- |
| `columns` | `number` | Atlas column count. |
| `rows` | `number` | Atlas row count. |
| `slices` | `number` | Number of occupied atlas cells. |
| `order?` | `"bottomToTop"` | First cell is the bottom slice. |

## SceneStackPose

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | bottom center in world units |
| `yaw?` | `number` | radians around world Y |

## SceneStackSize

| Field | Type | Meaning |
| --- | --- | --- |
| `material?` | `SceneMaterial` | Appearance applied to this placement or part. |
| `width` | `number` | Full width along local X. |
| `depth` | `number` | Full extent along local Z. |
| `height` | `number` | Full vertical extent in world units. |

## SceneWaterImpulse

A positive or negative strength displaces the simulated water surface.

| Field | Type | Meaning |
| --- | --- | --- |
| `strength` | `number` | signed displacement |

## SceneWaterSize

| Field | Type | Meaning |
| --- | --- | --- |
| `x` | `number` | full width |
| `z` | `number` | full depth |

## SceneWaterSpec

| Field | Type | Meaning |
| --- | --- | --- |
| `center` | `ScenePoint` | center of the water plane |
| `size` | `SceneWaterSize` | Full width and depth of the water footprint. |
| `terrain?` | `SceneHeightfield` | Sample this heightfield for bed depth. |
| `shape?` | `"ellipse"` | Elliptical footprint. |
| `reflection?` | `Image\|Canvas` | alpha silhouette panorama |

## SceneWaterWind

| Field | Type | Meaning |
| --- | --- | --- |
| `x` | `number` | world velocity along X |
| `z` | `number` | world velocity along Z |

## SceneWorldOptions

| Field | Type | Meaning |
| --- | --- | --- |
| `particleLimit?` | `number` | Shared capacity for live particles and reserved field slots. Defaults to 256. |
| `lighting?` | `"daylight"` | Enable the daylight renderer and its directional sun. |
| `shadowResolution?` | `number` | Directional shadow map width and height in pixels. Defaults to 1024. |
| `msaa?` | `number` | Samples for the solid scene canvas: 0 (default), 2, 4 or 8. |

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
