---
icon: lucide/move
---

# Movement and collision records

Look up capsules, characters, contact results, ground follow, hits, rays and query filters.

[← Options and results overview](../records.md)

## SceneCapsule {#scenecapsule}

| Field | Type | Meaning |
| --- | --- | --- |
| `feet` | `ScenePoint` | bottom of the upright capsule in world units |
| `radius` | `number` | Positive radius in world units. |
| `height` | `number` | full height including both rounded ends |

## SceneCapsuleContact {#scenecapsulecontact}

| Field | Type | Meaning |
| --- | --- | --- |
| `instance` | `SceneInstance` | Identity of the placement that was hit. |
| `sensor` | `boolean` | true for a sensor contact |
| `owner?` | `any` | game identity supplied at placement |
| `layer` | `string` | collision layer name |
| `fraction` | `number` | time of first blocking contact in [0,1] |
| `normal` | `ScenePoint` | outward unit normal |
| `penetration` | `number` | minimum separation distance for an embedded start |

## SceneCapsuleMotion {#scenecapsulemotion}

| Field | Type | Meaning |
| --- | --- | --- |
| `support?` | `SceneCapsuleSupport` | support selected by ground following |
| `stepped` | `boolean` | traversed a raised step |
| `feet` | `ScenePoint` | final feet in world coordinates |
| `displacement` | `ScenePoint` | actual travel including initial separation |
| `contacts` | `{ SceneCapsuleContact }` | contacts in resolution order |
| `exhausted` | `boolean` | contact budget ended with unresolved motion or penetration |

## SceneCapsuleSupport {#scenecapsulesupport}

| Field | Type | Meaning |
| --- | --- | --- |
| `instance` | `SceneInstance` | Identity of the placement that was hit. |
| `sensor` | `boolean` | Whether the placement acts as a nonblocking sensor. |
| `owner?` | `any` | Game identity shared by related placements. |
| `layer` | `string` | Collision layer, default "default". |
| `gap` | `number` | downward travel of the feet to first support |
| `point` | `ScenePoint` | world-space surface contact |
| `normal` | `ScenePoint` | outward unit normal |

## SceneCharacterSpec {#scenecharacterspec}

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

## SceneCollisionPlacement {#scenecollisionplacement}

| Field | Type | Meaning |
| --- | --- | --- |
| `sensor?` | `boolean` | query as a nonblocking sensor, defaults to false |
| `visible?` | `boolean` | draw this placement, defaults to true |
| `collision?` | `boolean` | include this placement in spatial queries, defaults to true |
| `layer?` | `string` | collision layer name, defaults to "default" |
| `owner?` | `any` | opaque game identity shared by related placements |

## SceneGroundFollow {#scenegroundfollow}

| Field | Type | Meaning |
| --- | --- | --- |
| `maxDrop` | `number` | maximum downward correction after movement |
| `stepHeight?` | `number` | maximum rise for a grounded horizontal move, defaults to zero |
| `maxSlopeAngle?` | `number` | maximum walkable slope in radians, defaults to pi/4 |

## SceneHit {#scenehit}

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

## SceneRay {#sceneray}

A nonzero direction is normalized by world raycasts. The maximum distance remains in world units.

| Field | Type | Meaning |
| --- | --- | --- |
| `origin` | `ScenePoint` | World-space ray start. |
| `direction` | `ScenePoint` | Nonzero world-space direction. |

## SceneSegmentHit {#scenesegmenthit}

For a swept sphere, point gives the sphere center when it first touches.

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | `number` | caller's collider ID |
| `fraction` | `number` | first contact on the closed segment, from zero to one |
| `point` | `ScenePoint` | world-space contact |

## SceneQueryFilter {#scenequeryfilter}

| Field | Type | Meaning |
| --- | --- | --- |
| `sensors?` | `"include"\|"only"\|"exclude"` | defaults to exclude for all spatial queries |
| `mask?` | `table<string, boolean>` | include layers mapped to true |
| `ignoreOwner?` | `any` | skip every placement with this owner |
| `ignore?` | `SceneInstance` | live instance in this world to skip |
