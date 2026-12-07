---
icon: lucide/box
---

# Experimental 3D

Scene3D lets a LÖVE game place solids in world space, draw them through a camera, and pick the surface under the cursor. Create the world once. Set the camera pose and viewport for the current view, then draw or query that same world. Your game owns input, movement and the meaning of a hit.

Begin with [Place and pick your first crate](../scene3d.md). It takes you from enabling the optional helper to checking the hit point and face normal in three camera views.

## Build a scene without assets

Start here to see what the world retains and how a camera picks it. With Tua and
LÖVE 11 installed, create an empty directory containing `tua.toml` and
`src/main.tua`. Put this in `tua.toml`:

```toml
source = "src"
out = "build"
target = "love11-luajit"

[scene3d]
enabled = true
```

Use this complete `src/main.tua`:

```tua
local world = Scene3D.world()
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(55) })
local center = { x = 0, y = 1, z = 3 }
local crate = world:addBox({
  center = center,
  size = { x = 2, y = 2, z = 2 },
  color = { 0.85, 0.45, 0.16 },
})
world:addPlane({ center = { x = 0, y = 0, z = 3 }, width = 10, depth = 10 })
camera:lookAt({ x = 4, y = 4, z = -5 }, center)

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera:setViewport(0, 0, width, height)
  world:draw(camera, "solid")

  local x, y = love.mouse.getPosition()
  local hit = world:raycast(camera:screenRay(x, y), 30)
  local label = "Sky"
  if hit then
    label = hit.instance == crate and "Crate" or "Floor"
  end
  love.graphics.print(label, 12, 12)
end

function love.quit()
  world:release()
end
```

Run `tua dev` from the directory containing the TOML file. Point at the
center of the window to read **Crate**, then at the exposed plane for **Floor**.
The box is two units tall. Its center at Y = 1 puts its base on the plane at Y = 0.
The camera looks at the box center, so resizing the viewport keeps the crate
under the center ray. Both the draw and the ray use the same two placements.

When extending this scene, put persistent placements and shared assets in setup,
advance moving objects in `love.update(dt)`, and submit per-view artwork in
`love.draw`. For example, a sprite enemy can have one persistent character
collider and a billboard submitted each time a camera draws. An overhead map
then sees the same enemy without advancing its simulation a second time.

## Choose a guide

| What are you building? | Guide |
| --- | --- |
| An overhead view and a perspective view that pick the same object | [Cameras, picking and screen effects](cameras.md) |
| A bridge over a walkable slope or a pond with walking wakes | [Placement, terrain and water](surfaces.md) |
| A character that rides a lift, detects a trigger or lands on a platform | [Movement, collisions and sensors](movement.md) |
| An actor that faces the camera or a field of plants that bends in the wind | [Billboards, sprite stacks and batches](sprites.md) |
| Textured triangles or an imported actor that triggers an event during a clip | [Meshes and animated models](models.md) |
| A landing burst, drifting dust or looping GPU embers | [Particle effects](particles.md) |
| A lamp that lights nearby props | [Point lights and daylight materials](surfaces.md#point-lights) |
| A level laid out in LDtk or painted with PNG maps | [Level authoring](../level-authoring.md) |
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
