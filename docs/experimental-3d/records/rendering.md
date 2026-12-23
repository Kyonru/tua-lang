---
icon: lucide/sun
---

# Camera, material and particle records

Look up projections, lights, fog, lens effects, materials, particle fields and emitter options.

[← Options and results overview](../records.md)

## SceneOrthoOptions {#sceneorthooptions}

| Field | Type | Meaning |
| --- | --- | --- |
| `projection` | `"orthographic"` | Select the camera projection at creation. |
| `span` | `number` | vertical viewport size in world units |

## ScenePerspectiveOptions {#sceneperspectiveoptions}

| Field | Type | Meaning |
| --- | --- | --- |
| `projection` | `"perspective"` | Select the camera projection at creation. |
| `fovY` | `number` | vertical field of view in radians |

## SceneProjection {#sceneprojection}

| Field | Type | Meaning |
| --- | --- | --- |
| `x?` | `number` | logical screen coordinate when projectable |
| `y?` | `number` | logical screen coordinate when projectable |
| `depth` | `number` | signed forward distance |
| `visible` | `boolean` | inside viewport and clipping range |

## ScenePointLight {#scenepointlight}

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | World-space origin. |
| `color` | `{ number }` | Linear RGB intensity multipliers |
| `range` | `number` | Positive world-space radius |
| `intensity?` | `number` | Defaults to 1 |

## SceneShadowSettings {#sceneshadowsettings}

| Field | Type | Meaning |
| --- | --- | --- |
| `enabled?` | `boolean` | Draw and sample the shadow map. Defaults to true. |
| `resolution?` | `number` | Shadow map width and height in pixels. Defaults to the world's `shadowResolution`. |
| `filter?` | `"soft"\|"hard"` | Blend four depth comparisons, or use one for hard texel edges. Defaults to soft. |

## SceneMaterial {#scenematerial}

| Field | Type | Meaning |
| --- | --- | --- |
| `color?` | `{ number }` | opaque RGB channels in [0, 1] |
| `outlineWidth?` | `number` | dark face-edge width in world units |
| `ditherLevels?` | `number` | ordered color levels per channel, integer from 2 to 256 |

## SceneDaylightMaterial {#scenedaylightmaterial}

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

## SceneFogProfile {#scenefogprofile}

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

## SceneTiltShift {#scenetiltshift}

| Field | Type | Meaning |
| --- | --- | --- |
| `center?` | `number` | sharp band position from 0 at the viewport top to 1 at its bottom, defaults to 0.5 |
| `width?` | `number` | sharp band height as a share of the viewport height, defaults to 0.2 |
| `falloff?` | `number` | share of the viewport height over which blur grows to full, defaults to 0.3 |
| `blur?` | `number` | largest blur radius as a share of the viewport height, up to 0.05, defaults to 0.01 |
| `angle?` | `number` | band rotation in radians, defaults to 0 |

## SceneDepthOfField {#scenedepthoffield}

| Field | Type | Meaning |
| --- | --- | --- |
| `focus` | `number` | sharpest distance along the view direction in world units |
| `range?` | `number` | depth that stays sharp around the focus, defaults to 0 |
| `falloff?` | `number` | depth beyond the sharp range over which blur grows to full, defaults to the focus distance or 1 |
| `blur?` | `number` | largest blur radius as a share of the viewport height, up to 0.05, defaults to 0.01 |
| `near?` | `boolean` | blur surfaces in front of the sharp range, defaults to true |

## SceneEmitterOptions {#sceneemitteroptions}

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | World-space origin. |
| `rate` | `number` | Emissions per second |
| `normal?` | `ScenePoint` | Defaults to +Y |
| `extent?` | `ScenePoint` | Axis-aligned spawn box half extents |

## SceneParticleFieldOptions {#sceneparticlefieldoptions}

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

## SceneParticleLayer {#sceneparticlelayer}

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

## SceneLineStyle {#scenelinestyle}

| Field | Type | Meaning |
| --- | --- | --- |
| `width` | `number` | Full ribbon width in world units. |
| `color?` | `{ number }` | RGB tint in [0,1]. |
| `image?` | `Image` | Cutout texture, stretched once between the endpoints. |
