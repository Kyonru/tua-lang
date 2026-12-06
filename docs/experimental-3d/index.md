---
icon: lucide/box
---

# Experimental 3D

Scene3D lets a LÖVE game place solids in world space, draw them through a camera, and pick the surface under the cursor. Create the world once. Set the camera pose and viewport for the current view, then draw or query that same world. Your game owns input, movement and the meaning of a hit.

Begin with [Place and pick your first crate](../scene3d.md). It takes you from enabling the optional helper to checking the hit point and face normal in three camera views.

## Choose a guide

| What are you building? | Guide |
| --- | --- |
| An overhead view and a perspective view that pick the same object | [Cameras, picking and screen effects](cameras.md) |
| A bridge over a walkable slope or a pond with walking wakes | [Placement, terrain and water](surfaces.md) |
| A character that rides a lift, detects a trigger or lands on a platform | [Movement, collisions and sensors](movement.md) |
| An actor that faces the camera or a field of plants that bends in the wind | [Billboards, sprite stacks and batches](sprites.md) |
| Textured triangles or an imported actor that triggers an event during a clip | [Meshes and animated models](models.md) |
| A fogged skyline or an effect that samples depth | [Fog, backgrounds and scene depth](rendering.md) |

## Work with two views of the same scene

Create the world and keep the handles for placed objects when the level loads. Update the character, animated model or water surface once per simulation step. For each view, set its camera pose and viewport, then draw the same world. Submit camera-facing art inside each draw callback so each camera sees the correct orientation. To inspect an object, use the camera for the viewport containing the pointer and compare the hit handle with the handle returned at placement.

Try this in `examples/scene3d-bridge`: place the starter crate once, switch views and pick its lid. Both cameras should report the same handle and world-space hit height. If a visible sprite cannot be picked, check which collision geometry you registered for it. [Geometry query guide](movement.md#choose-the-geometry-for-a-query)

## Compose an imported building with a moving part

A walk-in building exercises three independent inputs. The level bake supplies a
placement, the model pipeline supplies drawable geometry, and the game registers
collision shapes in a world. The following contracts were exercised with two
instances of the same building at different headings.

| Shipped Tua capability | Verified use |
| --- | --- |
| LDtk placement and numeric fields | Map an entity identifier to a prefab and select a heading and numeric fields in the level manifest. Moving the same instance retains its IID. A numeric speed reaches the typed consumer through the placement's `numbers` table. [Level authoring](../level-authoring.md) |
| Visual model import | A shared building asset and a separate door asset can each be drawn at multiple poses. Exporting the door relative to its hinge allows the game to apply the hinge rotation once. [Model import](models.md) |
| Solids, sensors and queries | Register boxes for jambs, lintel, door and loft, a ramp for the approach, and a sensor at the entrance. Ray hits report owner, layer, contact point and normal. A moved door collider participates in subsequent queries at its new pose. [Movement and queries](movement.md) |
| Optional runtime | A packaged LÖVE game that draws a 2D circle with the default configuration contains neither the Scene3D runtime modules nor a Scene3D import in emitted Lua. |
| Failed visual import | A truncated door GLB caused the mill build to fail. The last successful door import and emitted build survived byte-for-byte in this fixture. Restoring the GLB allowed the next build to succeed. |

**Demonstrated in game code.** The level owns one update list. Each instance
owns its moving door state and registered handles. The game composes a local
offset with the LDtk pose, shares the result between the door drawing and its
collider, and releases handles on removal or construction failure. Inspection
and conservative wall culling are also game policies. A sensor query can find
a doorway while a shot query skips sensors.

**Authoring boundary.** A visual re-export can widen a visible doorway while
the old collider still blocks passage. The mill generator exports a typed
companion describing boxes and a ramp. Its visual export alone does not update
those shapes. The strongest candidate for a subsequent engine change is an
opt-in, validated import of named primitive collision proxies in model-local
coordinates, with units and pivot visible in a preview. This would let artists
check the same dimensions used by rendering and queries before rebuilding a
level. It is a proposal. The demonstrated workflow uses the existing primitive
and model APIs.
