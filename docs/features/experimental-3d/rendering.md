---
icon: lucide/layers
---

# Fog, backgrounds and scene depth

Choose the output before drawing. A normal solid draw composites the camera viewport onto the current target. A direct draw fills a matching canvas and can supply readable depth. Use the background callback for a sky behind opaque geometry and draw the HUD after the scene.

| Goal | Draw path | What to check |
| --- | --- | --- |
| Keep HUD text crisp over a low-resolution scene | Draw to a [scene canvas](#draw-into-a-scene-canvas), upscale it, then draw the HUD | Text should stay crisp as world resolution changes. For mouse picks, map window pixels back to canvas pixels. |
| Put clouds behind trees and buildings | Use a [background callback](#draw-a-sky-through-gaps-in-opaque-geometry) | Clouds should show through the doorway and disappear behind its wall. |
| Fade scenery into haze and reduce submissions | Combine [camera fog](#color-the-scene-by-distance) with a matching batch cutoff | Check the edge of a grove while turning. Fog adjusts color; the cutoff controls which batches draw. |
| Blur or vignette the complete view | Use a [camera effect stack](cameras.md#animate-the-lens-and-stack-screen-effects) | Draw the HUD after the stack if text should stay sharp. |
| Make a later shader respond to opaque geometry | Request [readable scene depth](#sample-the-opaque-scene-depth) | Use the same projection and viewport for the depth and color passes. |

## Color the scene by distance

Set an optional RGBA fog profile on each camera. By default depth is measured along the viewing
direction in world units, using the same convention as `camera:project(point).depth`.

```lua
camera:setFog({
  startDepth = 5,
  middleDepth = 32,
  endDepth = 140,
  near = { 0.70, 0.52, 0.44, 0.00 },
  middle = { 0.53, 0.35, 0.59, 0.80 },
  far = { 1.00, 0.67, 0.62, 0.97 },
})
```

The renderer interpolates both color and strength between stops. Alpha zero keeps the
original surface color. A small middle depth brings the middle hue into nearby scenery.
Beyond the final depth the last color and strength hold. The optional `intensity` in
[0,1] scales all three strengths. Without a middle depth the middle stop is halfway.
Set `distanceMode = "ground"` for smooth transitions based on horizontal XZ
distance from the eye. Turning in place keeps a world point at the same palette
color. Optional `visibilityRange` fades scene coverage with a 4×4 screen-door
pattern over the outer quarter of the specified 3D eye distance, exposing the
background before a matching submission cutoff. Omit it to retain all geometry.
For haze that accumulates from the eye, set `density` to extinction per world
unit and use alpha 1 at each color stop. With uniform density, scene contrast
falls as `exp(-density * distance)`. The stops then control hue. Optional
`heightFalloff` decreases density exponentially above world Y zero. The
renderer integrates density along the sightline, including rays crossing Y zero.
The camera snapshots all values. Call `setFog` again to change a profile and
`camera:setFog()` to turn it off.

Shading happens in the solid scene pass after material coloring. It preserves sprite
cutouts and painted billboard opacity. The sky background, HUD and wireframe pass
keep their own colors. A world compiles its fog shader on first use. Render distance,
collision and queries are independent of the palette.

For a shorter scenery draw distance, pass an optional maximum camera depth to
`camera:sphereVisible(center, radius, maxDepth)` before submitting a compound prop.
Pass the same distance to `frame:billboardBatch(vegetation, maxDepth)` to reject
whole patches before drawing. Both use the nearest extent of the bounding sphere,
so a patch crossing the boundary remains visible. Omit the argument to keep the
full frustum. The distance is local to each submission. You can retain a skyline
mesh as a backdrop and continue querying the full collision world.

## Draw into a scene canvas

If the camera covers a complete LÖVE canvas, pass it as the fourth argument to
`world:draw(camera, "solid", submit, target)`. For example, bind
`love.graphics.setCanvas({ target, depth = true })`, draw a sky background,
then submit the scene to that same target. Scene3D preserves the color pixels,
clears depth for the new world draw, and restores the caller's graphics state.
The viewport must start at (0, 0) and match the canvas's logical dimensions.
Use the regular three-argument call when compositing a smaller viewport or
positioning the scene within an atlas.

With Shöve, set the camera viewport to the world canvas size. Convert a window
click before picking. A click in a letterbox bar should miss. This helper assumes
Shöve has been configured with the same virtual dimensions as the canvas:

```tua
local function pickInViewport(world, camera, windowX, windowY)
  local inside, x, y = Shove.screenToViewport(windowX, windowY)
  if not inside then return nil end
  return world:raycast(camera:screenRay(x, y), 40)
end
```

From `examples/3d/shove-scene3d`, run `tua dev` to try a complete version.
Pick the orange crate, press **Space** to change world resolution and pick it again. Its identity
should stay the same. [Shöve viewport guide](../shove.md)

## Draw a sky through gaps in opaque geometry

Register one background callback inside the solid scene submission. Tua runs it
after opaque geometry and cutout sprites have written depth, then draws translucent
paint. The callback uses scene-local canvas coordinates on both the direct canvas
and composited viewport paths. It starts with white color, replace blending and a
read-only equality test against the depth buffer.

```lua
world:draw(camera, "solid", function(frame)
  frame:background(function()
    love.graphics.setShader(skyShader)
    love.graphics.draw(skyImage, 0, 0, 0, width / skyImage:getWidth(), height / skyImage:getHeight())
  end)
end)
```

The vertex stage of `skyShader` must place the sky at cleared depth. Keep the
ordinary screen-space transform for X and Y, then set clip-space Z equal to W.

```glsl
vec4 position(mat4 transform_projection, vec4 vertex_position) {
    vec4 clip = transform_projection * vertex_position;
    clip.z = clip.w;
    return clip;
}
```

## Sample the opaque scene depth

Pass a matching readable depth canvas as the fifth argument to a direct solid
draw. Choose a supported depth format from `love.graphics.getCanvasFormats(true)`.
Use nearest filtering on the depth texture and bind a different render target before sampling it. Uncovered pixels
contain 1. The draw returns a scale for reconstructing forward depth in world units.

```lua
local scale = world:draw(camera, "solid", submit, colorCanvas, depthCanvas)
```

For perspective use `scale / (1 - d)`. For orthographic use `scale * d`.
Treat uncovered pixels separately. The orthographic far plane is fitted for
each draw, so retain the returned scale with its depth map. Alpha-cutout holes
leave the depth behind them visible. Translucent paint does not write depth.

## Provide depth from a custom renderer

Create one `Scene3D.depthPass()` per independent view. Call `pass:render(drawDepth)` once before drawing sprites, and bind the returned canvas to the sprite shader. The callback receives the active target’s logical width and height. Write scene depth in the red channel using the same units as sprite depth. The pass supplies a reusable, nearest-filtered float canvas, follows target size and DPI, clears uncovered pixels to far depth, and restores graphics state after drawing. It returns nil without calling the callback on hardware without renderable R32F. After the last consumer has finished sampling the map, call `pass:release()` to free its current canvas. Previously returned maps that you retained across a resize remain usable. The standard Scene3D solid pass already handles depth internally.

[Method signatures and return values](reference.md#screen-passes) · [Option fields](records/index.md)
