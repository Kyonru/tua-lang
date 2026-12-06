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
