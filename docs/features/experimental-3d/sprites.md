---
icon: lucide/images
---

# Billboards, sprite stacks and batches

Use a billboard for a facing sprite, a directional sprite for different views of an actor and a stack for a prop assembled from horizontal slices. In a field of repeated plants, a retained batch lets the camera reject whole patches. The individual and batched examples below share the same world coordinates.

Choose the artwork by moving the camera around the object:

| Object | Useful representation | What you should see on a quarter turn |
| --- | --- | --- |
| A glowing pickup or painted impact | Billboard or billboard art | The same silhouette stays readable as the camera turns. |
| An enemy with a front, side and back | Directional sprite sheet | With eight views, a quarter turn around a stationary enemy advances two cells on the horizontal row. |
| A chunky battery with a visible top | Sprite stack | The horizontal slices give the prop depth, including when seen from above. |
| A prop with a doorway or an asymmetric silhouette | [Imported model](models.md) | The side and back have their own geometry. Add a collider for the doorway. |
| A meadow with many copies of one plant | Billboard batch with sway | The base stays planted while the tip moves. Camera-facing cards still have a flat silhouette. |

## Draw a sprite in world space

Submit the sprite each frame in the solid pass. Load its LÖVE Image once. The renderer takes its aspect ratio from the image and measures height in world units.

```tua
world:draw(camera, "solid", function(frame)
  frame:billboard(image, feet, { height = 2, anchor = "feet", facing = "camera" })
end)
```

The defaults put the bottom center at the given position and face the camera, including in the overhead view. Use `anchor = "center"` for impacts or `facing = "upright"` to keep the vertical axis aligned with world Y. An upright sprite appears edge-on from directly overhead. Texels with alpha below 0.5 leave color and depth untouched. Other texels render opaque and can hide a farther sprite. Billboard submissions last for one draw and ray picking queries the retained world geometry.

Consecutive billboards with the same image, dithering and outline sampling share one draw call. Per-vertex tint lets differently colored strokes and sprites share that run. A sprite stack or a change in those settings starts a new run. Submission order is preserved, including where cutouts overlap at equal depth.

## Draw a directional sprite

Use `Scene3D.directionalSprite(sheet, { directions = 8 })` for one strip of eight views. Any positive count that fits the sheet works, including one. Use rows for art drawn from different heights:

```tua
local scout = Scene3D.directionalSprite(sheet, {
  columns = 8,
  rows = {
    { elevation = 0, directions = 8 },
    { elevation = math.rad(45), directions = 4 },
    { elevation = math.pi / 2, directions = 1 },
  },
})
-- Inside world:draw(...)
frame:directional(scout, { position = feet, yaw = heading }, { height = 1.4 })
```

All cells have the same pixel dimensions. Rows run top to bottom in increasing elevation. In each row, column one shows the character viewed from the front. Subsequent columns move the viewer from local +Z toward −X, around to the character's right. A four-view row uses front, right, back and left. Place shorter rows against the left edge. The column count defaults to the longest row.

Selection uses the current draw camera. Orthographic cameras use their view direction, and perspective cameras use the direction from the placement to the eye. Elevation is measured from the horizontal in radians. The closest authored row wins, with a midpoint selecting the lower row. Horizontal sectors wrap. At a vertical view with no horizontal azimuth the orthographic camera uses world +Z as its reference. A single view at either pole rotates its image around the quad center to follow the projected heading. Author the top of that image as forward. Set `rotate = false` to keep it fixed, or `rotate = true` to request this behavior on another single-view row.

Each placement submits one depth-tested quad. Compatible placements from the same sheet can batch across different frames of the atlas. Use the ordinary billboard style for height, anchoring and material. The caller owns the sheet.

## Paint an impact in world space

Create reusable local geometry once. X points right and Y points down. Stroke width and shape coordinates use world units. Draw each copy at a world anchor with its own size and opacity.

```tua
local ring = Scene3D.billboardArt(function(p)
  p:setColor(0.3, 0.85, 1)
  p:setLineWidth(0.06)
  p:circle("line", 0, 0, 1)
end)

world:draw(camera, "solid", function(frame)
  frame:billboardAt(impact, { facing = "camera", scale = 1.5, opacity = 0.7 }, ring)
end)
```

Use `rectangle("fill", x, y, width, height)`, `circle("fill", x, y, radius)`, their `"line"` variants or `line(x1, y1, x2, y2)`. Rotation is in radians. Scope translate, rotate, scale, color and stroke width with `push()` and `pop()`. The default stroke width is 0.05 and the initial color is opaque white. A ground-facing mark maps local X/Y onto world +X/+Z. Upright and camera facing follow the image billboard conventions.

A callback as the third argument to `billboardAt` creates geometry for this submission. Failed callbacks discard their triangles. A saved painter expires when the callback returns. Cached art uploads once on its first draw. On hardware supporting instancing, adjacent placements of the same cached art in depth order share a draw call; other hardware draws each placement in that order. For custom projection or HUD rendering, `ring:draw()` uses the active LÖVE transform, shader and tint. Painted submissions blend after opaque geometry and cutout sprites, depth-test against them, and sort by anchor depth, preserving submission order for ties. Intersecting translucent surfaces can require more than an anchor-depth sort.

## Place a sprite stack

The example’s green battery uses a 12-slice atlas. Load it once, then submit the same asset wherever you want a copy.

```tua
local sheet = image "assets/battery.png"
local battery = Scene3D.spriteStack(sheet, { columns = 4, rows = 3, slices = 12 })

-- Inside the solid draw callback:
frame:stack(battery, { position = feet, yaw = math.rad(90) }, {
  width = 1.5, depth = 1.1, height = 1.2,
})
```

Use equal-sized cells with no gutters. The first cell is the bottom slice. Cells proceed left to right, then down the next row. Unused trailing cells are allowed. Position is the center of the bottom slice, and the last slice sits at the specified height. A one-slice asset stays at its base. At zero yaw the top of the artwork points along +Z. The stack shares the box and billboard depth buffer. Add a box separately if the stack needs to participate in ray queries.

Walk around the battery to see the slice edges describe its depth. For a character whose limbs must move independently, use an [animated model](models.md#play-an-imported-actor) and a [character collider](movement.md#moving-a-queryable-character).

## Fields of static billboards

Use a retained batch when many upright cutouts share an image and their positions and sizes
stay fixed. Give each placement its feet position and height in world units. Build once when
loading and submit the handle each frame.

```tua
local reeds = Scene3D.billboardBatch(image, placements, 12)
world:draw(camera, "solid", function(frame)
  frame:billboardBatch(reeds)
end)
```

The optional third argument divides the XZ plane into square cells of that size. Each occupied
cell owns a static textured mesh. By default the vertex shader turns its quads toward the camera.
Set an individual placement’s `yaw` in radians to fix its plane in world space. Zero spans
world X and positive yaw turns the width axis toward −Z. Two placements at the same feet
with headings a quarter turn apart form a crossed tuft. Both support wind sway. The
renderer skips cells whose bounding sphere misses the view. Omitting the cell size keeps one
mesh, suitable for a compact patch. Smaller cells can save geometry work but increase draw
calls. Profile representative views before choosing a size. Placements within a cell retain
insertion order. Across cells, depth resolves visibility and the first submitted cell wins
at equal depth. Use immediate billboards for individually animated, styled or reordered sprites.

Call `reeds:release()` after its last draw. The caller owns the image. The runtime also culls offscreen line segments and painted art before drawing them. To skip a multi-part
prop before submitting any branches or sprites, use `camera:sphereVisible(center, radius)`
with a sphere enclosing the entire prop. This tests the camera frustum in world units,
including near-plane intersections and asymmetric projection offsets.

## Draw a world-space stroke

Inside the solid draw callback, call `frame:line3D(base, tip, { width = 0.12, image = bark })`.
Both endpoints are world positions. Width is the full width in world units. The optional image
covers one quad, with its top edge at the first endpoint. Set `color = { r, g, b }` to tint the stroke. The default is white.
Strokes share the cutout billboard batch and depth test. A coincident pair or a segment viewed
exactly end-on covers zero area. For a trunk that needs a visible end cap, use a mesh.

For many strokes sharing a style, create a batch once and refill it when the endpoints change.

```lua
local drops = Scene3D.lineBatch({ width = 0.014, color = { 0.65, 0.73, 0.74 } })

-- After updating the rain, snapshot each visible segment's world-space endpoints.
drops:clear()
for _, drop in ipairs(visibleDrops) do
  drops:add(drop.head, drop.tail)
end

world:draw(camera, "solid", function(frame)
  frame:lineBatch(drops)
end)
```

Submit the same batch to additional cameras before changing its contents. The shader turns
each segment toward the active camera. Instancing uploads seven floats per active segment
when the batch changes. Clearing retains its peak capacity for the next update. On renderers
without instancing the frame emits ordinary world-space strokes. Call `drops:release()`
when the scene closes.

## Bend vegetation in the wind

For vegetation that bends with the wind, pass a sway record as the third argument
to `frame:billboardBatch(plants, maxDepth, sway)`. The `x` and `z` fields are
horizontal tip displacement per unit of plant height. The renderer varies that
displacement across the field using `waveX` and `waveZ` (radians per world unit)
and a shared `phase` in radians. Advance the phase during simulation and submit the
same values to each view. Each patch keeps its static mesh and expands its culling
bounds to include the displaced tips. Feet stay fixed.

For an individual billboard, set `tipOffset = { x = dx, y = dy, z = dz }` in its
style to move its top edge in world units. Windmill Lane uses this to keep tree
impostors and close-up crowns moving in the direction of the same gust.

[Method signatures and return values](reference.md#billboards-and-painting) · [Option fields](records/index.md)
