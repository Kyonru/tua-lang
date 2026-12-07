# Virtual resolution and rendering layers

Use `Shove` when a game draws in fixed logical coordinates but its window can change
size. Tua bundles Shöve 1.0.7 on first reference. Typed source can use the built-in
`Shove` directly. An explicit `local shove = require("shove")` works in Tua or Lua.
Both access the same module. The upstream profiler and MIT notice accompany it.

Run `tua dev` in `examples/shove`. Resize the window and move the pointer over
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

Direct mode applies the viewport transform to window drawing. Layer mode renders to
virtual-resolution canvases and supports ordered layers, masks and shader effects.
Create layers and shaders during setup. Use `addEffect(layerName, shader)` to affect
one layer or `addGlobalEffect(shader)` for the composite. Draw a native-resolution HUD
after `endDraw()`. Shöve installs a resize handler when loaded.

For camera picking, convert window coordinates with `Shove.screenToViewport(x, y)`.
It returns an inside flag followed by the virtual x and y. Use those coordinates with
a camera configured for the virtual viewport. Depth-tested Scene3D rendering needs a
depth-capable target; this example exercises 2D layers.

See the [upstream guide](https://github.com/Oval-Tutu/shove) for fit modes, effects
and profiler controls.
