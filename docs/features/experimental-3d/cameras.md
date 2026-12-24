---
icon: lucide/video
---

# Cameras, picking and screen effects

A camera describes one view of a world. Use the bridge example to test a change from overhead and at eye level: keep one crate handle, aim both cameras at its lid and check that both picks return that handle. Apply lens effects after drawing the scene so they can be composed with your HUD.

## Frame, draw and pick a world

For camera controls, run `tua dev` from `examples/3d/scene3d`. Right-drag to orbit, scroll to zoom and use WASD to pan. Click an upward-facing surface to drop a beacon. Hold Tab for the overhead view or V for wireframe.

- **Place a box.** Call `world:addBox({ center = point, size = dimensions })`. All three axes use world units. Y points up, and size gives the full width, height and depth. The world copies the geometry and returns an identity handle.
- **Frame the scene.** Create `Scene3D.camera({ projection = "orthographic", span = 9 })`. The span is the visible vertical distance in world units. For perspective, pass `{ projection = "perspective", fovY = math.rad(55) }`. The vertical FOV stays fixed on resize. Call `camera:lookAt(eye, target)` and set the viewport in logical window pixels. At the default pose the camera looks along −Z with +X to its right.
- **Read the axes.** Scene3D is right-handed, like glTF: Y points up, and a camera that looks along −Z has +X on its right. Seen from above with north (−Z) at the top, +X points right and +Z points down, the way an image or an LDtk level lays out its columns and rows. A camera south of a level that looks north shows the level as its map does. A camera that looks straight down keeps north at the top.
- **Orbit a point.** Keep a target, yaw, pitch and distance in your controller. For each frame, compute the eye position on a sphere around the target and call `camera:lookAt(eye, target)`. Panning moves the target. Zooming changes the orbit distance, or the vertical span in overhead view. The controller lives in `examples/3d/scene3d/src/main.tua` in the Tua checkout.
- **Position a screen label.** `camera:project(point)` returns logical screen coordinates, signed forward depth and a viewport visibility flag. In perspective, points at or behind the eye omit x and y. Drawing clips edges at 0.01 world units in perspective and at the eye plane in orthographic mode.
- **Pick a surface.** Pass `camera:screenRay(x, y)` and a maximum world distance to `world:raycast`. Perspective rays start at the eye and diverge. Orthographic rays are parallel. Compare the returned handle to your crate, or clear the selection on a miss. [Ray hit fields and boundary cases](records/queries.md#scenehit)
- **Draw the preview.** Call `world:draw(camera)` in `love.draw`. An ordinary world defaults to wireframe edges in the current color. A daylight world defaults to the solid pass. Pass `"solid"` as the second argument for opaque depth-tested faces. Set the optional box `color` to three RGB values between zero and one. The solid pass uses its own depth buffer and composites its viewport onto the current window or canvas. Both modes restore the caller’s graphics state. Picking uses solid box geometry, including face interiors.

## Switch between perspective and overhead

In the asset-free scene on the [overview page](index.md#build-a-scene-without-assets),
add this callback beside `love.draw`. Press **1** for the original perspective view
and **2** for a top-down map. The existing draw callback sets the viewport on
whichever camera you select. The crate handle and the picking code work in both.

```tua
local perspective = camera
local map = Scene3D.camera({ projection = "orthographic", span = 10 })
map:lookAt({ x = 0, y = 8, z = 3 }, center)

function love.keypressed(key)
  if key == "1" then
    camera = perspective
  elseif key == "2" then
    camera = map
  end
end
```

For an off-center horizon, call `camera:setProjectionOffset(dx, dy)`. Both values are logical pixels relative to the viewport center, positive right and down. Projection, picking and the solid renderer share the offset. Set both to zero to center the lens. Set a new offset after resize if it should track a fraction of the new viewport.

## Animate the lens and stack screen effects

For a low-resolution pixel view, tilt-shift or depth of field, use the built-in
[camera lens settings](lens.md) instead of writing shaders.

Perspective cameras accept a vertical `fovY` in radians. Change it in place with `camera:setFovY(radians)` before drawing or picking. Projection and screen rays immediately use the new lens. Orthographic cameras use span.

Create a shader stack once per view. When removing the view, call `stack:release()` to free its intermediate canvases. The supplied shaders remain yours to reuse. A successful resize frees the old intermediate buffers. If allocation fails, the stack keeps its previous buffers and you can retry. Both stack and depth-pass release calls are idempotent and terminal. Call them outside the draw callback. Each pass samples the previous pass as its input texture, in list order. Send ordinary LÖVE shader uniforms to animate each effect independently.

```lua
local speedFX = Scene3D.effectStack({ motionBlur, vignette })

local function drawWorld()
  world:draw(camera, "solid")
end

function love.draw()
  camera:setFovY(math.rad(55 + 10 * boost))
  if boost > 0 then
    motionBlur:send("strength", boost)
    vignette:send("strength", boost)
    speedFX:draw(drawWorld)
  else
    drawWorld()
  end
  drawHUD()
end
```

The stack follows the active target’s size and pixel density. It allocates at first use and reuses up to two color canvases. Shaders should preserve premultiplied alpha when transforming transparent pixels. The callback and passes finish before the HUD draws. Skip the stack for a direct world draw when all effects are idle.

[Method signatures and return values](reference.md#camera-and-frame) · [Option fields](records/index.md)
