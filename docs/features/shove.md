---
icon: lucide/panels-top-left
---

# Virtual resolution and rendering layers

Use `Shove` when a game draws in fixed logical coordinates but its window can change
size. Tua bundles Shöve 1.0.7 when the project references it. Luau source can use
the built-in `Shove` directly. An explicit `local shove = require("shove")`
loads the same module from Luau or plain Lua. The upstream profiler and MIT
notice accompany it.

## Draw at a fixed logical resolution

Run `tua dev` in [examples/love/shove](https://github.com/Kyonru/tua-lang/tree/main/examples/love/shove). Resize the window and move the pointer over
the letterbox bars. The marker follows the pointer only inside the viewport.
The HUD is drawn on its own layer.

```tua
function love.load()
  Shove.setResolution(320, 180, { fitMethod = "aspect", renderMode = "direct" })
  Shove.setWindowMode(800, 600, { resizable = true })
end

function love.draw()
  Shove.beginDraw()
  love.graphics.circle("fill", 160, 90, 12)
  Shove.endDraw()
end
```

## Choose direct or layer rendering

Direct mode applies the viewport transform to window drawing. Layer mode renders to
virtual-resolution canvases and supports ordered layers, masks and shader effects.
Create layers and shaders during setup. Use `addEffect(layerName, shader)` to affect
one layer or `addGlobalEffect(shader)` for the composite. Draw a native-resolution HUD
after `endDraw()`. Shöve installs a resize handler when loaded.

## Convert pointer coordinates

```mermaid
flowchart LR
    Pointer["Window pointer"] --> Viewport["screenToViewport"]
    Viewport -->|Inside| Camera["Virtual x, y"]
    Viewport -->|Outside| Bars["Ignore letterbox bars"]
```

For camera picking, convert window coordinates with `Shove.screenToViewport(x, y)`.
It returns an inside flag followed by the virtual x and y. Use those coordinates with
a camera configured for the virtual viewport. Depth-tested Scene3D rendering needs a
depth-capable target; this example exercises 2D layers.

For [Layout picking](layout.md#pick-a-visible-item), also test the converted
point against the virtual rectangle. The inside flag can include the far
edge. In the 320 × 180 example, `viewport:contains(vx, vy)` rejects x = 320
or y = 180 so a click past the last pixel cannot select an item.

See the [upstream guide](https://github.com/Oval-Tutu/shove) for fit modes, effects
and profiler controls.

## Draw a low-resolution Scene3D world with a sharp HUD

Run `tua dev` in `examples/3d/shove-scene3d`. Aim with the mouse or D-pad. Space
or Start switches the world between 320×240 and 640×480. Esc, Select or Menu
exits. Resize the desktop window to see the letterbox bars.

1. Allocate a color canvas at the desired world resolution with `dpiscale = 1`.
   Use the same dimensions for `camera:setViewport(0, 0, w, h)` and
   `Shove.setResolution(w, h, { fitMethod = "aspect", renderMode = "direct" })`.
   Reuse the canvas until the world resolution changes.
2. Clear that canvas and call `world:draw(camera, "solid", nil, canvas)` **before**
   `Shove.beginDraw()`. Scene3D binds the depth attachment and clears depth for
   the pass. The game owns the color canvas; Shöve handles its presentation.
3. Draw the canvas between `Shove.beginDraw()` and `Shove.endDraw()`. Draw the
   reticle and text afterward in window coordinates.
4. For picking, pass the window pointer to `Shove.screenToViewport`. On an
   inside hit, pass the returned virtual coordinates directly to
   `camera:screenRay(vx, vy)`. A pointer in the bars clears the selection.

The example checks that the center ray hits the orange crate's near face at
Z = −1, and reads the center pixel to verify that the blue wall behind it
stays hidden. A desktop check at 800×480 also picked the crate, the wall and a
letterbox bar at the same three window positions at both world resolutions.

### RG35XX Plus measurements

Run `TUA_SHOVE_BENCH=1 love dist/shove-crate.love` after packaging with
`tua package --target love --name shove-crate`. Setting the variable to
`uncapped` requests VSync off. Both modes run small/native/native/small,
with 24 warmup frames and 120 measured presentation intervals per pass.
The camera, three boxes, reticle and native HUD are identical. Picking and
depth checks run during warmup.

| World resolution | FPS across two runs | Median frame time | p90 frame time |
| --- | --- | --- | --- |
| 320×240 | 59.92–59.93 | 16.69 ms | 16.92–16.99 ms |
| 640×480 | 59.94–59.95 | 16.67–16.69 ms | 17.00–17.03 ms |

These measurements used the physical RG35XX Plus, KNULLI, Mali-G31 and a
640×480 output. With VSync requested off, LÖVE reported zero and all four runs
still presented at 59.92–59.96 FPS. Both resolutions meet the display budget
for this scene. Presentation timing here cannot resolve spare GPU time or predict
the gain for a scene with expensive pixel shaders.

**Feature tour.** The tour converts a window pointer to virtual viewport coordinates.
Open
[`virtual_viewport.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/virtual_viewport.tua).
See the [build and run instructions](../getting-started/examples.md#examplesfeatures).
