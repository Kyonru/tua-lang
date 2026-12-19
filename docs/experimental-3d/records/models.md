---
icon: lucide/layers
---

# Sprites, meshes and model records

Look up billboard placement and style, directional layouts, sprite stacks and mesh or model geometry.

[← Options and results overview](../records.md)

## SceneBillboardPlacement {#scenebillboardplacement}

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | feet in world space |
| `height` | `number` | positive world height |
| `yaw?` | `number` | Fixed heading in radians around world Y. Omit to face the camera. |

## SceneBillboardStyle {#scenebillboardstyle}

| Field | Type | Meaning |
| --- | --- | --- |
| `tipOffset?` | `ScenePoint` | world displacement of the top edge; feet stay fixed |
| `material?` | `SceneMaterial` | Appearance applied to this placement or part. |
| `height` | `number` | positive height in world units |
| `anchor?` | `"feet"\|"center"` | Bottom center by default; center anchors impacts at their midpoint. |
| `facing?` | `"camera"\|"upright"` | Select the orientation of the artwork. |

## SceneBillboardSway {#scenebillboardsway}

| Field | Type | Meaning |
| --- | --- | --- |
| `x` | `number` | maximum X tip displacement per unit of height |
| `z` | `number` | maximum Z tip displacement per unit of height |
| `phase` | `number` | wave phase in radians |
| `waveX` | `number` | phase advance per world X unit |
| `waveZ` | `number` | phase advance per world Z unit |

## SceneDirectionalLayout {#scenedirectionallayout}

| Field | Type | Meaning |
| --- | --- | --- |
| `directions?` | `number` | equally spaced directions in a single-row atlas |
| `rows?` | `{ SceneDirectionalRow }` | atlas rows in increasing order of elevation |
| `columns?` | `number` | atlas columns, defaults to the largest direction count |

## SceneDirectionalRow {#scenedirectionalrow}

| Field | Type | Meaning |
| --- | --- | --- |
| `elevation` | `number` | viewing elevation in radians from -pi/2 to pi/2 |
| `directions` | `number` | horizontal frames starting in column one |
| `rotate?` | `boolean` | rotate a single camera-facing view with projected heading |

## SceneStackLayout {#scenestacklayout}

| Field | Type | Meaning |
| --- | --- | --- |
| `columns` | `number` | Atlas column count. |
| `rows` | `number` | Atlas row count. |
| `slices` | `number` | Number of occupied atlas cells. |
| `order?` | `"bottomToTop"` | First cell is the bottom slice. |

## SceneStackPose {#scenestackpose}

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | bottom center in world units |
| `yaw?` | `number` | radians around world Y |

## SceneStackSize {#scenestacksize}

| Field | Type | Meaning |
| --- | --- | --- |
| `material?` | `SceneMaterial` | Appearance applied to this placement or part. |
| `width` | `number` | Full width along local X. |
| `depth` | `number` | Full extent along local Z. |
| `height` | `number` | Full vertical extent in world units. |

## SceneMeshPose {#scenemeshpose}

Position locates the authored pivot. Omitted rotation is zero and omitted scale is one.

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | world position of the authored pivot |
| `pitch?` | `number` | Rotation around local X in radians. |
| `yaw?` | `number` | Y-axis rotation in radians. |
| `roll?` | `number` | Z-axis rotation in radians. |
| `scale?` | `ScenePoint` | positive scale on the local axes |

## SceneMeshVertex {#scenemeshvertex}

| Field | Type | Meaning |
| --- | --- | --- |
| `position` | `ScenePoint` | local coordinates relative to the authored pivot |
| `normal` | `ScenePoint` | local surface normal |
| `u` | `number` | Horizontal texture coordinate. |
| `v` | `number` | Vertical texture coordinate. |

## SceneModelAsset {#scenemodelasset}

| Field | Type | Meaning |
| --- | --- | --- |
| `parts` | `{ SceneModelPart }` | Ordered parts; material overrides use one-based indices. |

## SceneModelBounds {#scenemodelbounds}

| Field | Type | Meaning |
| --- | --- | --- |
| `min` | `ScenePoint` | lowest indexed vertex coordinates in model space |
| `max` | `ScenePoint` | highest indexed vertex coordinates in model space |

## SceneModelBox {#scenemodelbox}

| Field | Type | Meaning |
| --- | --- | --- |
| `center` | `ScenePoint` | world-space center |
| `size` | `ScenePoint` | full dimensions before rotation |
| `scale?` | `ScenePoint` | optional positive multiplier on the target dimensions |
| `pitch?` | `number` | Rotation around local X in radians. |
| `yaw?` | `number` | Y-axis rotation in radians. |
| `roll?` | `number` | Z-axis rotation in radians. |

## SceneModelPart {#scenemodelpart}

| Field | Type | Meaning |
| --- | --- | --- |
| `mesh` | `SceneMeshAsset` | Shared geometry for this part. |
| `material?` | `SceneDaylightMaterial` | Appearance applied to this placement or part. |
