---
icon: lucide/box
---

# Experimental 3D

Scene3D adds world-space placement, drawing and collision queries to a LÖVE
game. Start with a scene, follow a task, or look up the object you already have.

| I want to… | Start here |
| --- | --- |
| Run my first scene | [Build and pick a crate](#build-a-scene-without-assets). Two files, no assets. |
| Build a playable courtyard | [Move a player and route an enemy in 3D](../../tutorials/courtyard-3d/index.md). Walk, jump, switch cameras and replan around a gate. |
| Add something to a game | [Choose a guide](#choose-a-guide), or go straight to [a collectible pickup](movement.md#make-a-pickup). |
| Look up a call or return value | [API reference](reference.md) and [options and results](records/index.md). |

## Build a scene without assets

Install the [Tua CLI](../../getting-started/installation.md) and LÖVE 11. From an empty project directory, create a `src` folder. Save the following as `tua.toml` beside that folder.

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

From the directory containing the TOML file, run `tua check`, then `tua build`. Start the window with `tua dev`. Point at the
center of the window to read **Crate**, then at the exposed plane for **Floor**.
The box is two units tall. Its center at Y = 1 puts its base on the plane at Y = 0.
The camera looks at the box center, so resizing the viewport keeps the crate
under the center ray. Both the draw and the ray use the same two placements.

When extending this scene, put persistent placements and shared assets in setup,
advance moving objects in `love.update(dt)`, and submit per-view artwork in
`love.draw`. For example, a sprite enemy can have one persistent character
collider and a billboard submitted each time a camera draws. An overhead map
then sees the same enemy without advancing its simulation a second time.

**Feature tour.** The tour picks a placed box from above without opening a window. Open
[`box_picking.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/box_picking.tua).
See the [build and run instructions](../../getting-started/examples.md#examplesfeatures).

## Choose a guide

| What are you building? | Guide |
| --- | --- |
| An overhead view and a perspective view that pick the same object | [Cameras, picking and screen effects](cameras.md) |
| A chunky pixel-art view, a miniature tilt-shift look or a camera focus on the player | [Pixel view, tilt-shift and depth of field](lens.md) |
| A bridge over a walkable slope or a pond with walking wakes | [Placement, terrain and water](surfaces.md) |
| A character that rides a lift, detects a trigger or lands on a platform | [Movement, collisions and sensors](movement.md) |
| An actor that faces the camera or a field of plants that bends in the wind | [Billboards, sprite stacks and batches](sprites.md) |
| Textured triangles or an imported actor that triggers an event during a clip | [Meshes and animated models](models.md) |
| A landing burst, drifting dust or looping GPU embers | [Particle effects](particles.md) |
| A lamp that lights nearby props | [Point lights and daylight materials](surfaces.md#point-lights) |
| A level laid out in LDtk or painted with PNG maps | [Level authoring](../levels/authoring.md) |
| A fogged skyline or an effect that samples depth | [Fog, backgrounds and scene depth](rendering.md) |

## Work with two views of the same scene

Create the world and keep the handles for placed objects when the level loads. Update the character, animated model or water surface once per simulation step. For each view, set its camera pose and viewport, then draw the same world. Submit camera-facing art inside each draw callback so each camera sees the correct orientation. To inspect an object, use the camera for the viewport containing the pointer and compare the hit handle with the handle returned at placement.

Try this in `examples/3d/scene3d-bridge`: place the starter crate once, switch views and pick its lid. Both cameras should report the same handle and world-space hit height. If a visible sprite cannot be picked, check which collision geometry you registered for it. [Geometry query guide](movement.md#choose-the-geometry-for-a-query)

## Compose an imported building with a moving part

For a building with a swinging door, use three pieces of data:

1. The [level placement](../levels/authoring.md#place-entities-and-draw-routes-in-ldtk) supplies the instance ID, position and heading. Save the open state by that ID.
2. The [model](models.md) supplies the visible building and door. Put the door’s local pivot at its hinge so it swings around the jamb.
3. The [collision world](movement.md) supplies the walls, door blocker and entrance sensor. Apply the same hinge pose to the visual and blocker. When an artist widens the doorway, update the collision dimensions too.

To check the result, open one door. A center ray should pass through that opening,
a ray beside it should hit the jamb, and the other door should still block its own opening.
