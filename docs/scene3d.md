# Experimental 3D geometry

Scene3D lets a LÖVE game place solids in world space, draw them through a camera, and pick the surface under the cursor. Create the world once. Set the camera pose and viewport for the current view, then draw or query that same world. Your game owns input, movement and the meaning of a hit.

## Place and pick your first crate

Open `examples/scene3d-bridge` and run `tua dev` with a Scene3D-capable compiler. The starter supplies a deck, supports, three camera views and a picking HUD. For a new project, enable the helper in `tua.toml`:

```toml
[scene3d]
enabled = true
```

In typed source, use `Scene3D.world()` directly. In plain Lua, import the module with `require("tuascene3d")`. The compiler bundles it when the project enables Scene3D and compiled code references it.

**Place the crate.** In the starter’s `src/scene.tua`, insert this before the final `return`. Save to reload.

```tua
local crateHeight = 1
local deckTop = 3
local crate = world:addBox({
  center = { x = 0, y = deckTop + crateHeight / 2, z = 0 },
  size = { x = 1, y = crateHeight, z = 2 },
})
```

Y points up. The deck is centered at Y = 2.75 and is 0.5 units thick, so its top is at 3. The crate’s center is at 3.5, its base at 3 and its lid at 4. Size gives full dimensions along X, Y and Z. Putting the center at 3 would sink half the crate into the deck.

**Check it from three views.** Press **3** and point at the middle of the lid. The HUD should say **Added object · Top face**, with hit Y = 4 and normal (0, 1, 0). Press **1** and point at a vertical crate face. The hit normal’s Y component is zero. Press **2** to look through the opening beneath the crate. The fixed center ray should read **Clear**. All three views inspect the same world.

**Use the pick in game code.** This is the query behind the HUD. In a draw or input callback with access to the camera, world and crate handle, use the mouse position in logical window pixels:

```tua
local x, y = love.mouse.getPosition()
local hit = world:raycast(camera:screenRay(x, y), 30)
if hit and hit.instance == crate then
  print(hit.point.y, hit.normal.x, hit.normal.y, hit.normal.z)
end
```

The limit is 30 world units. A miss returns nil. The handle identifies the crate even if another object shares its dimensions or color. The bridge starter performs its equivalent pick in `src/main.tua`, where its camera lives.

## Choose the geometry for a query

| Authoring task | API | What participates |
| --- | --- | --- |
| Pick a surface with the mouse or a world-space ray | `world:raycast(ray, maxDistance)` | Retained boxes, closed ramps, finite planes and terrain in that world |
| Find floor height and grade at X/Z | `field:surface(x, z)` | One sampled heightfield. A deck above it needs a world ray to select that layer. |
| Check clearance for a moving player | `world:sweepCapsule(shape, delta)` | Upright boxes and ramps, horizontal planes and sampled terrain. The capsule starts at its feet. |
| Check whether a player can stand | `world:overlapCapsule(shape)` | Deepest reported penetration across the included shapes, or nil when clear |
| Sweep a projectile radius or find objects inside a blast | `world:sweepSphere(center, radius, delta)` or `world:overlapSphere(center, radius)` | Sampled terrain plus boxes, ramps and finite planes at any rotation |
| Trace a projectile against moving actors | `targets:castSegment(start, finish)` | Upright cylinders registered by ID in that collider space |
| Draw a duck, impact sprite or layered prop | `frame:billboard(...)` or `frame:stack(...)` | Visuals submitted for this draw. Add pickable geometry for interactions. |

## Move or remove a placed object

Keep the handle returned by `addBox`, `addRamp` or `addPlane`. Update any of its placement fields in world units and radians. Omitted fields retain their current values. Scale is absolute relative to the authored dimensions.

```tua
crate:setTransform({ center = { x = 2, y = 3.5, z = 0 }, yaw = math.rad(90) })
-- The next raycast sees the updated crate and returns the same handle.
world:remove(crate)
```

A failed transform leaves the previous placement intact. Removal invalidates the handle, and another world rejects it. Terrain can be removed; its sampled grid defines its spatial coordinates. When unloading a scene, call `world:release()` to invalidate its remaining instances and free its meshes, shader and render target. Images, stacks and cached art supplied by the caller can be reused in another world. Transform updates teleport static geometry. Games own rider motion for moving platforms.

## Frame, draw and pick a world

For camera controls, run `tua dev` from `examples/scene3d`. Right-drag to orbit, scroll to zoom and use WASD to pan. Click an upward-facing surface to drop a beacon. Hold Tab for the overhead view or V for wireframe.

- **Place a box.** Call `world:addBox({ center = point, size = dimensions })`. All three axes use world units. Y points up, and size gives the full width, height and depth. The world copies the geometry and returns an identity handle.
- **Frame the scene.** Create `Scene3D.camera({ projection = "orthographic", span = 9 })`. The span is the visible vertical distance in world units. For perspective, pass `{ projection = "perspective", fovY = math.rad(55) }`. The vertical FOV stays fixed on resize. Call `camera:lookAt(eye, target)` and set the viewport in logical window pixels. At the default pose the camera looks along +Z with +X to its right.
- **Orbit a point.** Keep a target, yaw, pitch and distance in your controller. For each frame, compute the eye position on a sphere around the target and call `camera:lookAt(eye, target)`. Panning moves the target. Zooming changes the orbit distance, or the vertical span in overhead view. The example keeps these controls in [typed game code](../examples/scene3d/src/main.tua).
- **Position a screen label.** `camera:project(point)` returns logical screen coordinates, signed forward depth and a viewport visibility flag. In perspective, points at or behind the eye omit x and y. Drawing clips edges at 0.01 world units in perspective and at the eye plane in orthographic mode.
- **Pick a surface.** Pass `camera:screenRay(x, y)` and a maximum world distance to `world:raycast`. Perspective rays start at the eye and diverge. Orthographic rays are parallel. A hit gives the instance handle, point, distance, normal, and an inside flag. A miss returns nil. Rays starting strictly inside hit at zero distance with a zero normal. Starting on a face returns distance zero and its outward normal for inward, outward and tangent rays. At an edge or corner the first touching axis in X, Y, Z order supplies the normal. Equal-distance hits select the first box added.
- **Draw the preview.** Call `world:draw(camera)` in `love.draw`. The default draws wireframe edges in the current color. Pass `"solid"` as the second argument for opaque depth-tested faces. Set the optional box `color` to three RGB values between zero and one. The solid pass uses its own depth buffer and composites its viewport onto the current window or canvas. Both modes restore the caller’s graphics state. Picking uses solid box geometry, including face interiors.

### Provide depth from a custom renderer

Create one `Scene3D.depthPass()` per independent view. Call `pass:render(drawDepth)` once before drawing sprites, and bind the returned canvas to the sprite shader. The callback receives the active target’s logical width and height. Write scene depth in the red channel using the same units as sprite depth. The pass supplies a reusable, nearest-filtered float canvas, follows target size and DPI, clears uncovered pixels to far depth, and restores graphics state after drawing. It returns nil without calling the callback on hardware without renderable R32F. After the last consumer has finished sampling the map, call `pass:release()` to free its current canvas. Previously returned maps that you retained across a resize remain usable. The standard Scene3D solid pass already handles depth internally.

### Test projectile travel against moving actors

Create a collision space once. Register an upright cylinder by a positive integer ID and its bottom center in world units. Call `setCylinder` with the same ID after movement or a size change. Use `setCapsule(id, feet, radius, height)` for rounded ends. Height includes both caps and must span the diameter. Both setters update the same spatial index and replace the previous shape at that ID. For a projectile with a positive collision radius, use `targets:castSphere(start, finish, radius)`. It sweeps the projectile center against the rounded capsule or the sides, caps and circular rims of a cylinder. The hit point is the projectile center at entry. A sphere already touching or overlapping a target reports fraction zero. The space copies the coordinates. Call `remove(id)` when the actor despawns.

```tua
local targets = Scene3D.colliders()
targets:setCylinder(42, { x = 2, y = 0, z = 8 }, 0.5, 2)
local hit = targets:castSegment({ x = 2, y = 1, z = 0 }, { x = 2, y = 1, z = 10 })
if hit then
  print(hit.id, hit.fraction, hit.point.z)
end
```

The nearest hit includes both endpoints. Starting inside or on a cylinder returns fraction zero, including for a stationary point. Ties select the smallest ID. A miss returns nil. The space indexes registered cylinders in X/Z and tests their sides and caps in 3D. For separately owned terrain or cover, clip the segment at the obstruction and decide which hit wins an exact tie. Damage, piercing and impact effects stay in game code.

### Place sampled terrain

Supply either the baked height array or a sampler as the second argument to `Scene3D.heightfield(grid, heights)`. A sampler receives world X and Z, returns a finite world-space Y and runs exactly once per vertex at construction in X-first row order. For example, `Scene3D.heightfield(grid, function(x, z) return 0.2 * math.sin(x + z) end)` produces a static field. Subsequent rendering and collision queries use the stored heights.

```tua
local field = Scene3D.heightfield({
  originX = -2, originZ = -1,
  cellsX = 1, cellsZ = 1,
  spacingX = 4, spacingZ = 2,
}, { 0, 0, 0, 4 })
local ground = world:addTerrain(field, { color = { 0.3, 0.6, 0.4 } })
local height, gradeX, gradeZ = field:surface(1, 0.5)
```

Provide one world-space Y value per vertex, with X advancing first. A grid of 16 × 16 cells takes 17 × 17 samples. Construction copies the grid and samples. Both rendering and queries split each cell between its high-X/low-Z corner and low-X/high-Z corner. Within the footprint, `surface` gives elevation and the two slopes in world units. Outside it, sampling extends the adjacent edge plane. Use `footprintRange(x0, z0, x1, z1)` for placement: it returns the lowest and highest elevation over the whole rectangle, or nil for an empty or overhanging footprint. These queries use colon method calls.

`world:raycast` picks terrain together with boxes and ramps and returns world distance and a unit normal. For collision, the terrain fills the space beneath the triangulated top within its closed footprint. A ray entering under an outer edge hits that boundary; a strictly embedded origin gives distance zero and a zero normal. The renderer draws the top triangles. For a velocity or segment calculation, `field:rayDepth(x,y,z,dx,dy,dz)` returns the parameter in origin + direction × parameter, or infinity on a miss. `field:corners(column,row)` returns the four world heights in X-first order for a zero-based cell, including for custom shaders.

### Interactive water and walking wakes

Place an elliptical surface with its center at the **water level** and its full width and depth
in world units. The terrain supplies the bed height. Omitting terrain gives the ellipse a
uniform depth of one world unit. The helper samples a static bed on creation.

```tua
local pond = Scene3D.waterSurface({
  center = { x = 9, y = 0.54, z = 12 },
  size = { x = 10.8, z = 8.4 },
  terrain = field,
})
local wake = pond:wakeEmitter()
-- After moving this actor, once per simulation update:
wake:move(actor.x, actor.feet, actor.z, dt)
pond:update(dt, { x = 0.85, z = 0.36 })
-- In each world's solid draw callback:
frame:water(pond)
```

Give each moving actor its own emitter. Steps push a crest ahead of the feet and a trough behind.
Dry ground, feet above the surface and teleports reset the stride. An emitter needs no manual
release. For isolated impacts call `pond:disturb(x, z, { strength = 0.35 })`; a negative
strength depresses the surface. It returns true for an accepted impulse. `pond:depthAt(x, z)`
returns water depth above the bed, or zero on dry ground and outside the ellipse.

The 49 × 37 wave grid advances at 20 Hz. The 147 × 111 painted texture refreshes for the
view's eye and daylight independently of simulation. For a custom room shader, consume
`pond:texture(eye, daylight)` before preparing the next view. This is one reusable canvas.
Pass an optional alpha-silhouette panorama to `pond:setReflection(image)`; the caller owns
that image. A surface owns its mesh, simulation texture, canvas and shader. Call
`pond:release()` at scene teardown.

A literal `Scene3D.waterSurface` member reference includes the water helper and its embedded
shader. If selecting the factory using a computed key, explicitly require `tuascene3d_water`
alongside Scene3D to declare the package dependency.

### Place and style a ramp

The ramp rises along local +X. Its base spans the full X/Z footprint, and its high end is vertical. Both boxes and ramps use the center of their bounds as the pivot. Tua multiplies each size dimension by its positive local scale, applies `roll` (Z), `pitch` (X), and `yaw` (Y) in that order in radians, then places the pivot at `center`. Positive yaw turns local +X toward world −Z. Picking returns world-space normals after scaling and rotation.

```tua
local moss = { color = { 0.38, 0.74, 0.46 }, outlineWidth = 0.025, ditherLevels = 5 }
world:addRamp({
  center = { x = 2, y = 0.5, z = 0 },
  size = { x = 2, y = 1, z = 1 },
  yaw = math.rad(90),
  scale = { x = 1.5, y = 1, z = 1 },
  material = moss,
})
```

Reuse the same material on boxes, ramps, image billboards and sprite stacks. Each placement or frame submission copies its values. An explicit placement `color` overrides the material color. In the solid pass, `outlineWidth` adds a black band inside each visible face edge, measured in world units. Triangle diagonals stay hidden. `ditherLevels` selects 2–256 levels per RGB channel with an ordered 2×2 screen-space pattern. Omit either setting to disable that effect.

For a billboard, pass the material with its height. For a stack, pass it with the dimensions of that instance. The material color multiplies the artwork. The black outline follows opaque texels along the cutout and the outer boundary of each sprite or slice. Transparent pixels stay clear, and the outline width uses the same world units as on solids.

```tua
world:draw(camera, "solid", function(frame)
  frame:billboard(beacon, feet, { height = 2, material = moss })
  frame:stack(battery, { position = feet }, { width = 1.5, depth = 1, height = 1, material = moss })
end)
```

### Find support while falling

The beacon measures each update’s downward travel under gravity. It casts from its previous feet position and limits the ray to that travel distance. An upward-facing hit lands the beacon at the contact point and clears its vertical speed. A miss advances the fall. Repeating the query when grounded catches the first step off a ledge, and a deck above the feet cannot pull the beacon up from the underpass. The example assumes a point starting in free space or on a surface, and handles downward motion only. [Typed falling example](../examples/scene3d/src/falling.tua)

For an off-center horizon, call `camera:setProjectionOffset(dx, dy)`. Both values are logical pixels relative to the viewport center, positive right and down. Projection, picking and the solid renderer share the offset. Set both to zero to center the lens. Set a new offset after resize if it should track a fraction of the new viewport.

### Draw a sprite in world space

Submit the sprite each frame in the solid pass. Load its LÖVE Image once. The renderer takes its aspect ratio from the image and measures height in world units.

```tua
world:draw(camera, "solid", function(frame)
  frame:billboard(image, feet, { height = 2, anchor = "feet", facing = "camera" })
end)
```

The defaults put the bottom center at the given position and face the camera, including in the overhead view. Use `anchor = "center"` for impacts or `facing = "upright"` to keep the vertical axis aligned with world Y. An upright sprite appears edge-on from directly overhead. Texels with alpha below 0.5 leave color and depth untouched. Other texels render opaque and can hide a farther sprite. Billboard submissions last for one draw and ray picking queries the retained world geometry.

Consecutive billboards with the same image, dithering and outline sampling share one draw call. Per-vertex tint lets differently colored strokes and sprites share that run. A sprite stack or a change in those settings starts a new run. Submission order is preserved, including where cutouts overlap at equal depth.

### Draw a directional sprite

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

All cells have the same pixel dimensions. Rows run top to bottom in increasing elevation. In each row, column one shows the character viewed from the front. Subsequent columns move the viewer from local +Z toward +X. A four-view row uses front, right, back and left. Place shorter rows against the left edge. The column count defaults to the longest row.

Selection uses the current draw camera. Orthographic cameras use their view direction, and perspective cameras use the direction from the placement to the eye. Elevation is measured from the horizontal in radians. The closest authored row wins, with a midpoint selecting the lower row. Horizontal sectors wrap. At a vertical view with no horizontal azimuth the orthographic camera uses world +Z as its reference. A single view at either pole rotates its image around the quad center to follow the projected heading. Author the top of that image as forward. Set `rotate = false` to keep it fixed, or `rotate = true` to request this behavior on another single-view row.

Each placement submits one depth-tested quad. Compatible placements from the same sheet can batch across different frames of the atlas. Use the ordinary billboard style for height, anchoring and material. The caller owns the sheet.

### Paint an impact in world space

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

### Place a sprite stack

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

For planned model imports, animation and character-controller work, see the [3D plan](plans/3d-support.md).

### One-way platforms

A finite plane has two blocking sides by default. Use `world:addPlane({ center = p, width = 4, depth = 2, collisionSide = "front" })` for a platform that a player can jump through from below. Its front is local +Y and rotates with the placement. Choose `"back"` to reverse it. The side setting applies to rays and volume queries. Rendering uses the existing plane material.

Sphere queries support rotated rectangles and rounded contacts at the finite edges. Upright capsules support horizontal planes. During motion a one-way plane accepts an approaching volume from its blocking side. A stationary overlap uses the capsule endpoint closest to that side. A thin box provides a distinct floor and ceiling when a deck needs thickness.

### Moving a queryable character

Use `world:addCharacter` when other objects need to pick, hit or collide with a moving upright capsule. The world stores its feet, radius and full height. The game supplies velocity, gravity and input, and draws the character using its current pose. A character collider works headlessly.

```tua
local body = world:addCharacter({
  owner = playerId,
  layer = "actors",
  feet = spawn,
  radius = 0.4,
  height = 2,
  maxDrop = 0.15,
  stepHeight = 0.25,
  maxSlopeAngle = math.rad(45),
})
local motion = body:move(delta, wasGrounded)
player.feet = motion.feet
local support = body:support(0.02)
if wantsToStand and body:tryHeight(2) then
  player.crouched = false
end
```

`body:move(delta, grounded?, filter?)` updates the collider before returning. Pass true for grounded movement to enable the configured steps and ground following. The default drop and step height are zero. `body:support(maxDrop, filter?)` uses the configured slope limit. `body:tryHeight(height, filter?)` resizes at the feet when there is clearance. All three skip the character itself and honor the caller’s query filter. `body:shape()` returns a snapshot for drawing or inspection. Editing a snapshot or movement result leaves the collider at its committed pose.

Raycasts and volume queries against a character use the cylindrical middle and both spherical ends. Set `sensor = true` for a character that should appear only in queries that include sensors. A moving solid character sees other solids at their current poses. Movement order belongs to the game. Remove the character at despawn with `world:remove(body)`. Removing it or releasing the world invalidates the handle.

### Sweeping player cover

Use sampled terrain, upright boxes and closed upright ramps for `world:sweepCapsule(shape, delta)`. The feet anchor, total height and radius describe an upright capsule. The height must be at least twice the positive radius. Delta is a displacement in world units. Boxes and ramps support yaw and positive nonuniform scale. A closed ramp has a walkable slope, a solid underside and finite side faces. Contacts on its edges and corners use the rounded query volume’s separation normal.

The first blocking contact gives the instance, travel fraction from 0 to 1, outward unit normal and initial penetration depth in world units. An embedded start returns fraction zero. A zero displacement tests overlap. Tangent and separating motion at a touching surface can continue. A clear sweep returns nil. The arena uses the result to keep tangential velocity while sliding along a crate. All included shapes must support capsule sweeping.

Use `world:supportCapsule(shape, maxDrop, maxSlopeAngle?, filter?)` to find a walkable surface within a vertical drop in world units. The slope limit is measured from horizontal in radians and defaults to 45°. The result includes the placement, owner, layer, sensor flag, outward normal, world-space contact point and the vertical gap. To follow the ground, subtract `support.gap` from the feet height. On a ramp the contact point is offset from the capsule’s vertical axis. A zero drop checks for current contact, treating gaps up to `radius × 1e-12` as zero to absorb roundoff after snapping. The result is nil for a ledge beyond reach, an embedded start or a steep first blocker. At equal travel and penetration the flatter surface wins. The query leaves the capsule in place, so a jumping character can skip ground following.

To stand from a crouch, call `world:canResizeCapsule(shape, standingHeight, filter?)`. It keeps the feet fixed and checks the path of the upper hemisphere for clearance. Ending exactly against a ceiling is allowed. One-way surfaces and filters follow the same rules as sphere sweeps. Shrinking or keeping the current height always fits. Both heights must be finite and span at least the capsule diameter. The query leaves the shape untouched, so the game can update its stance and camera tween together when it returns true.

Use `world:moveCapsule(shape, delta, filter?)` when game code owns the character’s pose. It sweeps the requested displacement, separates initial penetrations and projects the remaining travel along each blocking surface. Read `result.feet` for the final pose, `result.displacement` for the actual change and `result.contacts` for velocity or grounding decisions. The input shape and displacement are reusable. Each contact fraction refers to that sweep’s remaining travel. The filter selects blockers with the same rules as `sweepCapsule`; the default skips sensors. The solver resolves up to six contacts. A repeated zero-time tangent contact on the same face receives a separation of `min(1e-8, radius × 1e-8)` world units to clear floating-point roundoff. If the next sweep still blocks, `result.exhausted` is true and the unresolved travel is discarded. To follow ground after a grounded move, pass a fourth argument, such as `world:moveCapsule(shape, delta, filter, { maxDrop = 0.25 })`. The solver sweeps downward from the resolved pose, using the same filter and optional `maxSlopeAngle`. A walkable hit sets `result.support`, lowers the feet by its gap and includes that correction in the displacement. A ledge beyond reach leaves the character airborne. Upward requests and exhausted moves skip the probe. Omit the settings while jumping or falling to let the game apply gravity.

Set `stepHeight` alongside `maxDrop` to try stairs on grounded horizontal moves. For example, `{ maxDrop = 0.15, stepHeight = 0.3, maxSlopeAngle = math.rad(40) }` allows a 0.3-unit rise. If sliding leaves horizontal travel unfinished, the solver checks for support at the start, clearance for the full lift and horizontal travel, then a higher walkable landing. A successful step sets `result.stepped` and returns the landing in `result.support`; its gap is measured from the raised pose. While stepping onto the upper edge of a flat box, the top face qualifies the tread and the contact normal still describes the rounded capsule. This lets short ticks climb the same stair as long ticks and lets a paused character keep its footing. Rejected steps keep the ordinary slide result. Zero or omitted step height disables the retry. A low ceiling that blocks the configured lift prevents stepping.

```tua
local shape = { feet = player.feet, radius = 0.4, height = player.height }
local motion = world:moveCapsule(shape, { x = vx * dt, y = vy * dt, z = vz * dt })
player.feet = motion.feet
for _, contact in ipairs(motion.contacts) do
  if vy < 0 and contact.normal.y > 0.7 then vy = 0 end
end
```

Use `world:overlapCapsule(shape, filter?)` to inspect an entire capsule at a fixed pose. It returns the deepest initial penetration or nil. For a round volume use `world:sweepSphere(center, radius, delta, filter?)` against sampled terrain or arbitrarily rotated boxes and closed ramps. A sphere uses its world-space center and a positive radius. Sweeps return the earliest blocking contact. `world:overlapSphere(center, radius, filter?)` returns an array of all penetrating contacts in placement order, one per instance. A sphere just touching a surface has zero penetration and is absent from the array.

A heightfield uses its rendered triangles and the outer vertical sides of its footprint. A sphere can graze a ridge or the footprint boundary even when a center ray misses. An upright capsule contacts this downward-filled solid with its lower rounded end. For an embedded start the reported correction clears the field. In a concave valley where resolving one face would leave another penetration, the query supplies an upward escape distance.

Volume queries and raycasting accept an optional final filter. For example, `world:sweepCapsule(player, delta, { ignore = deck })` skips the deck during a ramp crossing while still stopping at crates. Use `world:raycast(ray, distance, { ignore = picked })` to pick the next surface behind an object. The handle must be live and belong to the queried world. The filter applies only to that call.

### Collision layers and owners

Give each placement a named `layer` and optionally an `owner`. A layer describes which queries should see it. An owner identifies the game object behind one or more colliders.

```lua
world:addBox({ center = feetCenter, size = bodySize, layer = "actors", owner = player })
world:addBox({ center = shieldCenter, size = shieldSize, layer = "actors", owner = player })
local shot = { mask = { cover = true, actors = true }, ignoreOwner = player }
local hit = world:raycast(ray, 80, shot)
if hit then
  print(hit.layer, hit.owner, hit.distance)
end
```

The default placement layer is `"default"`. Omitting `mask` includes every layer. An empty mask accepts none. Keys are case-sensitive layer names with boolean values. Reuse the same filter across queries. A mask, an ignored instance and an ignored owner can all apply together. Tables used as owners compare by identity. Overlaps return one contact per matching instance, so two colliders can report the same owner.

Boxes, ramps and planes accept these fields in their placement record. Use `world:addTerrain(field, material, { layer = "ground" })` for terrain. Filters apply before shape checks, so a capsule query can select upright boxes in a world that also contains terrain. Rendering draws visible geometry across all layers.

### Collision-only and decorative placements

Set `visible = false` on a box to use it as a collider for a sprite stack. Both solid and wireframe views hide the box, while picking, sweeps and overlaps can still hit it. The runnable Scene3D example uses the battery stack’s position, yaw and dimensions for its hidden box. Click the top of the battery to drop the beacon onto it.

Use `collision = false` to draw decorative geometry that spatial queries pass through. Both flags default to true and are independent of layer masks. Boxes, ramps and planes accept them in the placement record. Terrain accepts them in its third argument alongside the layer and owner. Changing a primitive’s transform preserves its flags.

### Nonblocking sensor queries

Set `sensor = true` on a placement to make it a pickup or trigger volume. All ray, sweep and overlap queries skip sensors by default, including standing clearance. Pass `sensors = "only"` for sensors alone or `"include"` for sensors and solids. Query results expose a boolean `sensor` field. Layer masks and exclusions still apply. A placement with `collision = false` participates in neither kind of query.

```tua
world:addBox({
  center = pickupCenter,
  size = pickupSize,
  visible = false,
  sensor = true,
  layer = "pickups",
  owner = pickupId,
})
local nearby = world:overlapSphere(playerCenter, radius, {
  sensors = "only",
  mask = { pickups = true },
})
```

Each overlap call samples the current world. The game can compare owners between simulation ticks when it needs enter and leave events.


### Finite planes

`world:addPlane({ center = { x = 0, y = 0, z = 0 }, width = 10, depth = 6 })` places a zero-thickness rectangle centered on the local X/Z plane. It accepts the same material, Euler rotations and positive scale as a box. Both sides render and accept ray hits. The contact normal faces the incoming ray, with local +Y used for coplanar rays. A plane has no interior. Use a box for a deck with thickness and player capsule collisions.

### Animate the lens and stack screen effects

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

### An existing Play build reports a missing Scene3D method

Build a fresh copy of the same project with the same compiler and compare its emitted Scene3D runtime with the failing build. Tua preserves files it treats as project overrides. A runtime file from an older build can therefore survive a compiler upgrade if its ownership entry in the output manifest was cleared. Back up the affected output and inspect local runtime customizations first. For a confirmed stock file, move that file aside and rebuild with `tua build --no-cache`. Run the original Play configuration and check that the rebuilt runtime exposes the method. Keep intentional overrides and update their API compatibility explicitly.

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

## Indexed textured triangles

Create an indexed mesh once during loading. Each vertex supplies a position relative to the artist's pivot, a normal, and texture coordinates. Indexing starts at one. The base-color texture can be a LÖVE Image or Canvas. A mesh samples the current canvas contents on each draw. Finish drawing into the canvas before submitting the mesh, and release the texture after its last use. Windmill Lane uses a canvas to cache painted terrain with a lightmap. The current pass samples the base-color texture without lighting and uses the same alpha cutout and depth buffer as sprites.

```lua
local normal = { x = 0, y = 0, z = -1 }
local sign = Scene3D.indexedMesh(image, {
  { position = { x = -1, y = 0, z = 0 }, normal = normal, u = 0, v = 1 },
  { position = { x = 1, y = 0, z = 0 }, normal = normal, u = 1, v = 1 },
  { position = { x = 0, y = 2, z = 0 }, normal = normal, u = 0.5, v = 0 },
}, { 1, 2, 3 })

world:draw(camera, "solid", function(frame)
  frame:mesh(sign, { position = { x = -2, y = 0, z = 5 } })
  frame:mesh(sign, { position = { x = 2, y = 0, z = 5 }, yaw = 0.4 })
end)
```

Both submissions use one GPU mesh. Each pose can supply positive local-axis scale and pitch, yaw and roll in radians, following the same rotation order as box placement. Author a separate collider if the mesh should block movement or shots. Call `sign:release()` after its final draw. The caller retains the texture.

## Route a courier, move a lift and detect entry

The freight yard in `examples/scene3d-yard` uses these calls. Press **R** to route the courier, **G** to change the gate and **L** to carry the purple passenger.

```tua
local points = { startFeet, gateFeet, sideFeet, goalFeet }
local links = { { 2, 3 }, { 4 }, { 4 }, {} }
local route = world:routeCapsule(body:shape(), points, links, 1, 4, {
  ignore = body,
  mask = { cover = true },
})
```

Each row in `links` contains the IDs reachable from that waypoint. Describe walkable surfaces with directed links, including the connections at each end of a bridge. Give the deck and underpass different IDs. At query time Tua sweeps the capsule along candidate links and returns the shortest clear route by 3D distance. The returned array includes both endpoints. A disconnected goal returns `nil`. Request another route when cover changes. This search is designed for small authored graphs. Ground support, the ability to jump a gap, and movement along the chosen route belong to the controller.

```tua
local traveled = lift:translateWithRiders({ x = 0, y = rise, z = 0 }, passengers)
local actualRise = rise * traveled
local monitor = world:monitorSphere(0.6, { sensors = "only", mask = { pickups = true } })
local entered, exited = monitor:update(playerFeet)
```

Supply live characters in the same world. The lift carries candidates whose feet already touch it. A ceiling or wall encountered by a rider clips the whole group's displacement. Process jumping before the lift update when a jump should detach immediately. The game owns the platform's track, clearance for the platform itself and momentum at departure.

Keep one monitor per observer and poll after simulation updates. The first poll reports current contacts as entered. Moving away or removing a sensor produces one exit on the next poll. A removed handle can still be compared by identity. An overlap that begins and ends between polls requires a sweep.

## Transition between imported model clips

In `examples/scene3d-actors`, press **W** to walk and **Space** to attack. Call `player:transitionTo("walk", 0.2)` to blend from the visible local joint pose into the advancing walk clip over 0.2 seconds. Translation and scale interpolate linearly. Rotation follows the shortest quaternion arc. Interrupting a transition starts from the current visible pose. Pausing freezes both clocks. Seeking cancels the blend and samples the destination clip. A zero duration switches immediately. Each instance owns its pose and shares its model resources.

### Trigger gameplay at a clip marker

The zombie's attack reaches full extension at 0.5 seconds. After each simulation update the example reads `attacker:markerCrossings("attack", 0.5)`. A nonzero count can trigger a contact check or a sound; looping clips can return multiple crossings after a long frame. The count covers the previous time exclusively and the new time inclusively. Marker times are in seconds, greater than zero and up to the clip duration. Trigger immediate actions when starting a clip. Reading the count twice gives the same answer. Play, transition and seek clear it. During a blend the destination clip supplies the timing. A paused or zero-length update reports zero.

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

### Draw into a scene canvas

If the camera covers a complete LÖVE canvas, pass it as the fourth argument to
`world:draw(camera, "solid", submit, target)`. For example, bind
`love.graphics.setCanvas({ target, depth = true })`, draw a sky background,
then submit the scene to that same target. Scene3D preserves the color pixels,
clears depth for the new world draw, and restores the caller's graphics state.
The viewport must start at (0, 0) and match the canvas's logical dimensions.
Use the regular three-argument call when compositing a smaller viewport or
positioning the scene within an atlas.

### Draw a sky through gaps in opaque geometry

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

### Sample the opaque scene depth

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
