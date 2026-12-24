---
icon: lucide/box
---

# 3D support for Tua and the Zombie Arena showcase

**Status: proposed architecture and API.** The starting point is Tua revision `ccc44d15` and the game's `experiment/sprite-arena` working tree. API examples below describe the proposed release. The existing Tua camera provides a working precedent for opt-in runtime inclusion. [Camera example](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/camera.tua) · [Architecture](../../project/architecture.md)

## Release objective

A developer should be able to start with an image, place it over walkable ground, point a camera at it, and shoot a ray through the cursor. The same world should then support a shoulder camera, an overhead view, a stack of sprite slices, procedural impact graphics, and a bridge with two traversable levels. Ship a supported LÖVE 11.5 desktop implementation, typed authoring tools, runnable examples and an independently packaged showcase.

The first release targets textured and colored geometry, terrain, sprites, kinematic characters and collision queries. Static model import is a follow-on to the depth renderer. Node and skeletal animation have proposed follow-on milestones after static model import. General rigid-body dynamics, shadows and networking remain later design decisions. A low-level indexed triangle mesh provides an extension point for authored geometry.

## Ownership

| Layer | Owns | Consumer |
| --- | --- | --- |
| Game simulation | Entity identity, health, input mapping, weapon definitions, damage, dash cooldowns, friction tuning and effects | Existing ECS, stores, signals and projectile pool |
| Spatial world | Static geometry instances and their transforms, colliders, broad phase, queries and contact geometry | Movement, aiming, AI, placement and camera obstruction |
| Camera | Pose, lens, viewport, world/screen conversion | Any view of the same simulation |
| Renderer | Mesh uploads, material and texture bindings, depth attachments, culling, draw ordering, transient submissions | World geometry and per-view sprites or effects |
| Tua tooling | Public type contracts, asset facts, opt-in inclusion, diagnostics, completions and packaging | CLI, LSP, VS Code and ordinary Lua callers |

**One source of geometry.** Adding a walkable ramp creates an instance referencing one geometry descriptor. The renderer derives its triangles and the world derives its collider from that descriptor and transform. Updating an instance invalidates both caches before the next query or draw. Multiple cameras read the same world. Temporary visual submissions have frame lifetime. Neither drawing a duck nor switching cameras advances simulation.

A separate [prefab and programmable object exploration](../programmable-objects.md) uses placement handles and collision owners to prototype reusable game objects and their lifetimes.

## Proposed authoring API

Use one opt-in built-in module value, `Scene3D`, with ordinary constructors and methods. Plain Lua loads `require("tuascene3d")`. Keep the existing `Camera` module's established 2D behavior. A structural point with numeric `x, y, z` accepts the game's existing position components. Vector operators and FFI are optional future optimizations. Scalar hot paths, reusable buffers and typed output parameters can be benchmarked independently. [Vectors](../../features/vectors.md)

```tua
local duck = image "assets/images/objects/duck_outline_brown.png"
local world = Scene3D.world()
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(75) })
local crate = world:addBox({
  center = { x = 2, y = 0.5, z = 4 },
  size = { x = 2, y = 1, z = 2 },
  color = { 0.56, 0.43, 0.28, 1 },
})
local feet = { x = 2, y = 1, z = 4 }
camera:lookAt({ x = 0, y = 2, z = -5 }, feet)

function love.draw()
  camera:setViewport(0, 0, love.graphics.getWidth(), love.graphics.getHeight())
  world:draw(camera, "solid", function(frame)
    frame:billboard(duck, feet, { height = 2, anchor = "feet", facing = "upright" })
  end)
end
```

`world:draw` submits retained geometry automatically. It supplies a frame object for dynamic draws and restores the caller's LÖVE graphics state even on callback failure. A game can draw its existing HUD immediately afterward. GPU resources are initialized on the graphics thread. World creation, geometry queries and camera math can run headless.

### Primitive coverage

| Authoring task | Available in the experiment | Planned support and first check |
| --- | --- | --- |
| Place solid level geometry | Boxes, closed wedge ramps, finite planes and sampled heightfields share render and picking geometry. Placed primitives support transforms and materials. | On each shape, compare a rendered point with the point and normal returned by a ray. |
| Draw procedural artwork in 3D | Image billboards, horizontal and elevation-based directional sprites, sprite stacks, cached and transient painters for circles, rectangles and lines | Draw a ring crossing a crate edge and verify that the crate hides only the covered pixels. |
| Place other solid shapes | | An indexed triangle mesh is the extension point. Dedicated sphere, cylinder and cone mesh constructors have no scheduled milestone. |
| Query a moving volume | Upright capsule sweeps and overlaps against upright boxes and closed ramps. Sphere sweeps and overlaps against both shapes at any rotation. | Sampled terrain supports both volumes. The arena checks sphere clearance on both sides of its ramp toes. Qualify continuous player traversal as part of the kinematic controller. |

Placement feedback supports keeping `center` and full `size`. The experimental box and ramp share roll, pitch and yaw rotations and positive, per-axis scale. Both rendering and picking apply local scale, pivot rotation, then placement. Material is a per-object styling option across renderable types. Boxes and ramps use base color and face edges. Billboards and individual stack placements use the same record for tint and cutout edges. All use world-unit outline width and ordered color dithering. Extend the same contract to future meshes, terrain and procedural billboard art. Future transform work should exercise a mutable instance pose and imported pivots using the same asymmetric prop. Before extending materials, test colored silhouette-only outlines and palette-based dithering against actual artwork. The existing black face edges and RGB quantization are the reference for comparison.

| Proposed call | Contract |
| --- | --- |
| `Scene3D.camera(options)`, `camera:lookAt(eye, target, up?)` | Perspective vertical FOV in radians or orthographic vertical span in world units. Provide a deterministic fallback up axis for an overhead view. Reject zero view direction. |
| `camera:project(point)`, `camera:screenRay(x, y)` | Projection returns screen x/y, signed forward depth and visibility. A ray has an origin and unit direction. Perspective rays diverge from the eye. Orthographic rays start on the near plane and run parallel. Both honor viewport offsets and resize. |
| `world:addBox(spec)`, `addPlane(spec)`, `addRamp(spec)`, `addMesh(spec)` | Return stable instance handles. Define box size as full extents, plane as a finite rectangle and ramp as a closed wedge. Planes default to both sides. Front-only and back-only placements use local +Y to define the front. Use a thin box for a deck whose underside must block movement and shots. Mesh collision is opt-in static triangle collision. |
| `Scene3D.heightfield(spec)`, `world:addTerrain(field, options)` | A field holds origin, rectangular cell counts, X/Z spacing, and row-major vertex heights. Accept samples or bake a sampling function once at load. Triangulate consistently. Share samples and diagonal choice between GPU mesh, interpolation, normals and rays. |
| `instance:setTransform(pose)`, `world:remove(instance)` | World owns the instance. Stale handles produce a diagnostic runtime error. Translation, rotation and positive geometry dimensions cover v1 placement. |
| `world:raycast(ray, maxDistance, filter?)` | Return the nearest accepted hit or nil. Hit contains distance in world units, point, outward unit normal when defined, instance handle and optional game tag. Define start-inside as distance zero with an inside flag. Break distance ties by stable instance ID. Filters support layers and an ignored owner. |
| `world:sweepCapsule(shape, delta, filter?)`, `world:overlapCapsule(shape, filter?)` | Sweeps return first time of impact in [0,1], normal and owner. Overlap handles existing penetration, including a standing-clearance test. A support query casts down from the body's current feet and distinguishes a bridge deck from the ground below. |
| `frame:billboard(image, position, style)` | Specify world height, anchor, tint, optional sprite quad and facing. Upright sprites rotate about world Y. Camera-facing sprites align to the view plane. Ground-aligned artwork supports overhead views. |
| `frame:billboardAt(position, style, paint)` | The typed painter offers `circle`, `rectangle`, `line`, color and stroke width in local world units, with +Y down for 2D authors. Multiple shapes share one world anchor and depth treatment. Restrict and document painter commands so they can be batched. Cache static art explicitly. |
| `Scene3D.spriteStack(sheet, layout)`, `frame:stack(asset, pose, size)` | Validate frame rectangles, slice count and bottom-to-top ordering once. Draw parallel world-horizontal quads with world width, depth and height. Yaw rotates the stack. Geometry gets normal depth testing per slice. |
| `world:release()` | Explicitly releases world-owned GPU resources and invalidates handles. Caller-supplied images remain caller-owned. Shared stack or mesh assets have separate documented lifetimes. |

**Coordinate contract.** Use world units, Y up, +Z forward at yaw zero, +X right and positive yaw towards +X. At the API boundary screen positions use LÖVE logical pixels from the viewport's top left. Clip-space conventions and high-DPI target conversions belong to the backend. Use true camera pitch; the arena's horizon-offset approximation will have different framing near the top and bottom of the screen. Specify near/far distances, clipping and unit conversions in the first executable fixtures.

**A single encounter through three cameras.** A first-person rig follows the tweened eye and reads relative mouse deltas. A shoulder rig orbits a target and sweeps its camera boom against cover. An overhead rig follows in orthographic projection with a stable camera-up reference. Ship these as small typed examples initially. For shoulder aiming, raycast from the crosshair to choose the intended point, then sweep the shot from the actual muzzle. A camera that can see around a crate must still respect a blocked muzzle.

## Rendering and spatial implementation

Start with indexed LÖVE meshes and a custom vertex shader applying model, view and projection matrices. Use an explicit depth attachment and own viewport, cull, depth, blend and shader state for the pass. Handle window and offscreen targets, resize, graphics reset and nested 2D drawing. Report unsupported depth formats and required capabilities at renderer creation. Record the selected backend in diagnostics.

Draw opaque geometry first. Draw alpha-cutout ducks and stack slices with alpha rejection and depth writes. Draw translucent rings, sparks and soft sprites with depth tests, disabled depth writes and stable back-to-front sorting. Document the ordering limit of intersecting translucent surfaces. The primitive painter generates camera-plane triangles or strokes. A textured-quad path can support pre-rendered complex 2D art. Validate sorting, reversed submission order, feet anchoring, near-plane clipping and partial occlusion under the bridge using GPU pixel tests. Reuse buffers and material groups. The current game's per-pixel terrain and bridge raycaster is a visual reference during migration.

Start with analytic box and ramp queries, heightfield grid traversal, and a spatial index for static mesh triangles. Query precision, edge inclusion and slope normals must be consistent at triangle seams. Use swept segments or spheres for projectiles and bounded substeps for character movement. Expose contact normals and walkable-angle policy so game code can project gravity onto the slope tangent and carry dash momentum into a slide. Keep dash duration, cooldown, crouch camera tween and weapon effects in the game. Downward sweeps select support from the current elevation. Upward sweeps stop a jump against the underside of a deck.

The heightfield generator is replaceable. Zombie Arena can supply its deterministic, two-octave Perlin sampler, level the bridge approach and bake the field once. Boxes, decks, ramps and planes remain individually placeable instances. Instance geometry can overhang the terrain and carry a material, collision layer and game tag. Geometry edits and terrain replacement need explicit rebuild/invalidation semantics; v1 can rebuild a whole static field at a load boundary.

## Static model import

The current preview draws depth-tested solid boxes and wireframe outlines, picks boxes, and renders image billboards and sprite stacks. The prerequisite for imported props is a depth-tested renderer for indexed triangles with positions, normals, UVs and a base-color texture. Prove this with a textured mesh and a billboard that crosses behind it before introducing file parsing. [Current Scene3D preview](../../features/experimental-3d/scene3d.md)

Load a model asset once and share its mesh buffers, textures, material bindings and authored node transforms across instances. Each placement owns a world pose, identity and optional collider. Preserve the artist’s pivot and compose the placement with the asset’s node transforms. For a walkable crate, author a simple box collider relative to the same placement. Keep a feet pivot, a box center and the visual bounds distinguishable in the placement preview. This lets a prop change artwork while retaining its gameplay footprint.

| Input | Proposed support and acceptance criteria |
| --- | --- |
| GLB | Start with a static glTF 2.0 scene in a single GLB containing a textured crate. Preserve the hierarchy or bake equivalent transforms. Verify units, orientation, triangle winding and normals with a labeled, asymmetric mesh. Report unsupported required extensions and features outside the static profile, including skins and animation clips. |
| glTF | Use the same glTF decoder for JSON and GLB containers. Resolve and track referenced buffers and images relative to the asset under the project’s allowed roots. Change only a texture, rebuild and confirm the packaged prop updates. [glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html) |
| OBJ | Import static polygon meshes into the same representation. Triangulate supported faces, preserve independent position, normal and UV indices, and follow supported MTL base-color and texture references. Make source scale and up-axis explicit import settings. Report unsupported face or material features against their source files. |
| FBX | Offer opt-in **build-time conversion to the supported static GLB profile**. An artist can keep an FBX as the source of a prop and place its converted model like any other instance. Select a converter only after testing pivot and parent transforms, unit and axis conversion, material mapping, and embedded and external textures. Evaluate host availability and redistribution terms before bundling a converter. Autodesk’s C++ SDK is one candidate. [Autodesk FBX SDK](https://aps.autodesk.com/developer/overview/fbx-sdk) |

Use Tua’s asset pipeline for conversion. Include source files, sidecar materials and textures, converter version and import settings in the cache inputs. Point diagnostics at the original asset and identify the affected node or material. During authoring, a failed conversion should leave the last working preview available. A release build must report the failure. Verify that the packaged game opens on a machine with only the game installed. [Asset pipelines](../../tooling/asset-pipelines/index.md)

**Crate exercise.** Start with the runnable bridge starter and participant brief in `examples/3d/scene3d-bridge/README.md`. The [observer sheet](bridge-session.md) includes the independent checks and session record. For model-import qualification, give the author a crate with an off-center latch, a feet pivot and a translated parent. Ask them to replace the bridge crate’s visual, rotate it 90 degrees, stand on it, shoot its latch side and walk underneath. Record which face the ray hits and compare the foot height and underpass clearance with the procedural crate. Repeat with equivalent glTF, OBJ and converted FBX fixtures as each importer lands. Place a second copy and verify shared mesh resources and independent instance handles before freezing the model API.

## Animated models

The opt-in animation profile ships in the macOS preview. GLB and glTF share the same decoder, FBX converts on the build host, and OBJ uses the static path. Static imports diagnose clips or skins. See the [model pipeline guide](../../tooling/asset-pipelines/index.md) for supported tracks, authoring settings, playback controls and costs.

| Milestone | Implementation contract | Exit test |
| --- | --- | --- |
| A. Animate rigid parts | Retain addressable nodes, their parent relationships and their local rest transforms. Sample a named clip’s translation, rotation and scale tracks in local space, then compose with the parent and the placed instance. Document supported interpolation modes and diagnose unsupported tracks at import. | Open a crate lid around an offset hinge with the crate rotated on the bridge. Check the hinge and latch positions at the start, midpoint and end of the clip. The crate base stays on the deck. |
| B. Animate a skinned mesh | Import the skeleton, inverse bind matrices, vertex joint indices and weights. Share mesh buffers, skeleton definitions and clip data across instances. Each instance owns its active clip, playback time, loop state and evaluated joint pose. | Spawn two zombies from one asset. Loop the walk clip on one while the other plays an attack once. Pause or restart the attacker and verify the walker continues from its own time. Check the bind pose and a hand position at a known attack frame in the packaged game. |
| C. Qualify animated FBX conversion | Extend the build-time FBX converter profile to preserve node hierarchy, bind pose, joints, weights and named clips in the generated GLB. Record converter version and animation settings in the asset cache key. Report any dropped clip or unsupported rig feature against the source asset. | Convert an FBX export of the same test rig. Compare clip names, durations, bind pose and sampled hand positions with the reference GLB using documented tolerances. Run the two-zombie test from a clean package. |

**Playback and gameplay.** Advance playback once per simulation update. All cameras draw the same evaluated pose. The world instance owns placement and the character controller owns movement. Use in-place walk and attack clips for the first fixture, with an explicit gameplay collider on each enemy. Decide root motion, animated hitboxes, blending and animation events separately when a game requires them.

## What the showcase must demonstrate

The gameplay target is the pace of a DOOM-style arena shooter with 2D art in a navigable 3D environment. The design reference for a small LÖVE implementation is g3d's accessible camera and textured geometry API. Adopt the camera/matrix/mesh technique behind the Tua contract. Decide at the first renderer prototype whether any upstream implementation code is worth vendoring, with license review and backend tests. [g3d](https://github.com/groverburger/g3d)

| Experience | Baseline in the game | Required showcase evidence |
| --- | --- | --- |
| Launch from the UI | Tua's **Zombie Arena** run entry passes `--zombie-arena`. The environment variable `ZOMBIE_ARENA=1` also selects it. | Add a candidate run entry during migration. Test launch from the editor, CLI and packaged game. Preserve the regular range and its profile. |
| Move and shoot in first person | WASD, relative mouse look, reticle, rifle image, HUD and weapon switching | Orbit the same encounter in third person, then inspect it from overhead. Camera changes preserve enemy identity, simulation time, projectile positions and HUD counts. |
| Enemies and assets stay 2D | Upright foot-anchored duck sprites pursue and deal contact damage. Waves replenish after a clear. | Show two ducks at different elevations and a duck partially concealed by the deck. Verify that changing view never rotates its damage volume or advances its attack. |
| A room with enough runout | 48 × 48 world units, central bridge with two ramps and an open underpass | Travel both routes, shoot under the bridge, and dash beyond the old 24 × 24 footprint. The visible boundary stops both bodies and shots. |
| Subtle generated ground | The arena bakes two layers of gradient noise on a 16 × 16 cell grid. The central approach is graded level. | Preserve the gentle relief, lightly faceted triangles, and repeatable map. Show a naturally diagonal slide on a hill. Walk through the seam between terrain and a placed ramp. |
| Place objects independently | Two crates have tops at 1.25 and 2.1 units. A deck and ramps form the bridge. | Jump from ground to crate to crate. The Scene3D example floor uses a finite, two-sided X/Z plane with material and transform support. Verify its authored front side from above and back side from below. Use a closed deck where both sides must block. |
| Artwork drawn with code | Rifle impacts draw lines, scatter impacts draw rotated rectangles, plasma draws a ring | Demonstrate all three on an enemy and on a wall, with animated scale/alpha and per-pixel cover. The rifle, reticle and HUD can still be drawn in ordinary LÖVE screen space. |
| Sprite stacks | The optional solid arena renderer places a twelve-slice battery on the first crate alongside image and procedural billboards. | Supply an actual slice sheet in the upstream example. Place a stack beside an ordinary billboard, orbit through 360 degrees and take an overhead view. Hide the lower slices behind a crate and verify their depth independently. |
| Session and combat loop | Three weapons, wave progression, contact damage, cooldown feedback, pause on focus loss, restart on death | Replay the same inputs with both backends. Pausing freezes movement, cooldowns and effects. Restart clears live shots and transient draws. Repeating a draw or adding a second viewport produces zero additional kills, shots or effects. |

### Character movement and camera feel

Provide an optional reusable kinematic helper on top of the spatial queries. This fills a real authoring gap: a user should be able to walk on a box without writing a contact solver. The game chooses acceleration, gravity and actions. The helper accepts a requested displacement and resolves collisions. Use a vertical capsule whose reference point is its feet. Height includes both hemispheres; reject a height smaller than twice the radius.

| Character and volume operations on the experimental branch | Behavior |
| --- | --- |
| `world:addCharacter({ feet, radius, height, stepHeight, maxDrop, maxSlopeAngle, layer, owner })` | Creates a queryable kinematic collider and returns a handle. Game ECS owns the entity and removes the handle at despawn. World destruction releases remaining handles. |
| `body:move(delta, grounded?, filter?)` | Sweep to the earliest blocking contact, consume the remaining displacement along the contact tangent, and return actual displacement and contacts. Use a bounded iteration count and a documented world-unit skin tolerance. Reject nonfinite inputs. Stop on unresolved penetration and report it to the caller. |
| `body:support(maxDrop)` | Return a walkable hit below the feet, including point, normal, gap and instance. Respect maximum slope. A short ground-follow distance maintains ramp contact. A large ledge drop clears support so gravity can take over. |
| `body:tryHeight(height)` | Resize anchored at the feet. Return false if the expanded capsule overlaps blocking geometry. Use this result to choose the camera tween target. Update the queryable collider synchronously on success. |
| `world:sweepSphere(center, radius, delta, filter?)`, `world:overlapSphere(center, radius, filter?)` | Return the earliest travel hit or one overlap per accepted instance, respectively. Use for camera-boom clearance, finite-size projectiles and splash candidates. Deduplicate owners before applying damage. |

The stateless movement solver is available as `world:moveCapsule(shape, delta, filter?)` for ECS and game-owned poses. The arena physical-cover mode uses its ordered contacts for velocity clipping. A continuous capsule route crosses sampled ground, climbs a ramp and reaches a box deck at 30, 60 and 120 Hz without exhausting the contact budget. Feet-anchored stance clearance is available as `world:canResizeCapsule(shape, height, filter?)` and is used by the arena before standing in physical-cover mode. Game-owned poses can query walkable ground with `world:supportCapsule`, including the allowable drop, slope limit and contact point. Grounded controllers can optionally pass a maximum drop and slope to `moveCapsule` to follow support after resolving travel. The same settings accept an optional step height for swept up/across/down stair traversal. Registered characters now share these operations with the stateless solver. Rays, sphere queries and capsule queries see their exact current capsule. Lifetime, sensor filtering, caller exclusions, synchronous pose updates and crouch clearance have headless coverage. Arena combat offers indexed cylinders and capsules for selectable weapon hitboxes.

A typical game tick samples input, updates stance and intended velocity, applies gravity, calls `body:move(velocity × dt)`, and reads support/head contacts. An outward support normal (n) gives the downhill vector `gravity - n * dot(gravity, n)`. Use the normalized horizontal projection for player intent and its grade for acceleration. Looking sideways while sliding changes aim. It must not change the downhill direction. Keep the current arena's horizontal acceleration curve as the parity target when adopting capsule contacts.

| Interaction | Current arena tuning to reproduce | Acceptance route |
| --- | --- | --- |
| Walk, jump and fall | Standing speed 8 units/s, crouched speed 4, gravity 24 units/s², grounded jump impulse 7.8 units/s. Horizontal player movement is substepped at up to 1/120 s. | Let both a player and an enemy walk off the bridge. Capture at least one airborne position between deck and ground. Jump under the deck, hit the underside, fall, then verify a second jump becomes available on landing. |
| Crouch and aim | C or Ctrl changes collision height from 2 to 1.15. Camera eye moves from 1.55 to approximately 0.89 above the feet over 0.16 s using reversible smoothstep easing and a ceiling clamp. | Release halfway through the tween. The camera reverses continuously, remains below the ceiling, and supplies the same eased reference height for aiming and muzzle placement. Under a low deck, standing waits for clearance. |
| Slide | Crouch on support and apply downhill acceleration, including from rest. Preserve incoming downhill speed, allow cross-slope strafe, respect deliberate uphill input, and apply friction on runout. | Run both mirrored bridge ramps and a noise slope with X and Z grade. Rotate the camera mid-slide. Jump at the bottom and retain horizontal momentum. Compare equal-duration runs at 30, 60 and 120 Hz. |
| Dash and slide carry | Holding Shift runs at 12 units/s. Double-tapping within 250 ms starts a 0.24 s horizontal dash at 20 units/s. Entering a slide from a sprint or dash multiplies horizontal speed by 1.25 once. Jumping can carry dash velocity until landing. Recharge takes 1.2 s from activation. Use normalized WASD direction or camera forward when idle. Ground braking after a dash is 9 units/s² with crouch held and 55 on release. | Compare distances after dash → C and dash → release. Reject a second dash during cooldown. Show remaining time in the HUD. Test collision against a thin crate and diagonal dash into a corner. |

### Combat, simulation and presentation

Weapon numbers below are the current game's baseline, in world units and seconds. Keep them in game content. The renderer consumes a shot's position and visual style. Collision and elapsed simulation time determine its impact.

| Slot | Shot | Refire | Presentation and interaction |
| --- | --- | --- | --- |
| 1, pulse rifle | One bolt at 33 units/s | 0.14 s | Gold projectile, muzzle flash and short radial line sparks. |
| 2, scattergun | Seven pellets at 28 units/s | 0.55 s | Center pellet plus six spread directions. Each pellet resolves its own hit and fading diamond. |
| 3, plasma launcher | One orb at 11 units/s | 0.8 s | Blue orb and expanding ring. Query enemies within a 2.5-unit blast radius, then test line of sight from the impact against solid geometry. |

On fire, choose an aim point with `screenRay` and a nearest-hit query. For the baseline arena, advance each shot over a segment from its previous to its next position. Resolve the earliest world or actor intersection in that segment. A miss at the end of a short segment remains in flight. Use a sphere sweep for a weapon whose authored *collision radius* is positive; its visual size is a separate property. A spatial filter ignores the shooter's own collider. Hit data identifies the enemy even if its drawn billboard is clipped or culled. Consume the attack once, emit an impact event, then release the projectile after its final use. Keep the fading effect in a separate lifetime so pool reuse cannot move an old impact. Test the same shot with a frame spike, a thin wall, an enemy beyond it, and another enemy inside the plasma radius but behind cover.

Arena parity ends with the current three weapons. The subsequent catalogue integration should exercise one existing elemental attack end to end: acquire a pooled projectile carrying its attack snapshot, hit an ECS enemy, apply the existing damage/status rules, publish the result through the existing signal or store, and draw the effect in two views. Compare the damage and event count with the combat regression fixture. Use animation quads and existing image assets for drawing; keep progression and saved profile state in their established owners.

### Authoring examples for the missing pieces

The painter and sprite stack are implemented. The painter accepts a transient callback or a reusable Scene3D.billboardArt asset. See the Scene3D guide for the executable forms and current shaping and depth semantics. Later lifecycle and controller snippets remain proposals.

```tua
-- Local painter coordinates are world units with +Y down.
frame:billboardAt(impact, { facing = "camera" }, function(p)
  p:setColor(0.3, 0.85, 1, opacity)
  p:setLineWidth(0.06)
  p:circle("line", 0, 0, radius)
  p:rectangle("fill", -0.04, -0.04, 0.08, 0.08)
  p:line(-radius, 0, radius, 0)
end)
```

A billboard submission captures the draw commands during the callback. Each submission starts with identity local transform and default paint state. Support scoped translate, rotate and scale so the scattergun diamond can be drawn as a rotated square. Keep the callback's painter valid only during submission. A failed callback discards its partial geometry and restores the caller's state. Specify pivot and local axes for upright, camera-facing and ground-aligned modes. At an overhead singularity an upright sprite uses its last valid heading or a documented default. Ground-aligned artwork remains a deliberate asset choice.

```tua
local layers = image "assets/crate_layers.png"
local crateArt = Scene3D.spriteStack(layers, {
  columns = 12,
  rows = 1,
  slices = 12,
  order = "bottomToTop",
})
-- Each draw references the same loaded slice geometry and texture.
frame:stack(crateArt, { position = crateFeet, yaw = crateYaw }, {
  width = 1.8,
  depth = 1.2,
  height = 1.0,
})
```

Treat `position` as the bottom-center anchor. Read sheet cells left to right, then top to bottom. For N > 1, slice i lies at `height * i / (N - 1)` for zero-based i. A single slice sits at the anchor. Validate divisibility, positive extents and frame count before GPU upload. Expose a collision-only box through the geometry descriptor's `visible = false` and `collision = true` options. This lets a stack look like art while a simple stable volume supports the player. A cosmetic stack can be drawn without registering any collider.

```tua
local field = Scene3D.heightfield({
  originX = -24,
  originZ = -24,
  cellsX = 16,
  cellsZ = 16,
  spacingX = 3,
  spacingZ = 3,
}, arenaGroundHeight)
world:addTerrain(field, nil, { layer = "ground" })
```

Call `sample(worldX, worldZ)` once per vertex at construction; it returns world-space Y. Alternatively accept exactly `(cellsX + 1) * (cellsZ + 1)` finite samples, X varying fastest. For the current 48-unit arena that is 289 values. Preserve the arena's cell split along `u + v = 1`, and bake the same samples into render vertices and query data. The showcase uses a broad Perlin layer, a weaker offset/rotated detail layer and a smooth transition into the bridge foundation. Sampled relief in the prototype is roughly 0–1.3 units. Store the baked fixture for cross-platform parity; regeneration from the game's sine-based gradient hash may vary between math libraries. The generation technique follows [Red Blob Games' terrain-from-noise article](https://www.redblobgames.com/maps/terrain-from-noise/).

## Decisions to settle before freezing the API

### One object owns the pose

Give custom props the same placement convenience as built-in geometry. The proposed `world:addObject(spec)` binds an optional visual asset and a collider to one pose. A reusable asset can be shared by many instances. An instance owns its world membership, transform and local offsets. A collision hit returns the instance and its game-supplied owner. A game using ECS can keep its entity ID as that owner and write its pose through one adapter.

```tua
-- Proposed fixture. The stack origin is the center of its bottom slice.
local crate = world:addObject({
  pose = { position = crateFeet, yaw = 0 },
  visual = { stack = crateArt, size = { x = 2, y = 1, z = 2 } },
  collider = {
    shape = "box",
    size = { x = 2, y = 1, z = 2 },
    offset = { x = 0, y = 0.5, z = 0 },
  },
  tag = "crate",
})
```

Treat `addBox` and similar constructors as shortcuts for the same instance model. Specify anchor, pivot, radians, local-to-world transform order and supported scales in one place. A view-facing sprite affects only the visual's orientation. Rotate a non-square crate 90 degrees and compare a ray hit, its visible long edge and the character standing on it. Remove it, allocate another object in its slot, and verify that an old handle cannot act on the replacement. Use generation-checked, world-scoped handles. Ship root-level poses first; hierarchy and inherited scale can follow an actual authoring need.

### Preview placement before committing it

Separate selecting a surface, finding a valid pose and inserting the object. A placement preview consumes a ray hit, the candidate shape and a policy. It returns a candidate pose, support instance and a reason when invalid. The preview creates no world member, so repeated cursor motion cannot add colliders or select its own ghost. Recheck the proposed pose when the user commits it.

| Placement policy | Question it answers | Fixture |
| --- | --- | --- |
| Upright at anchor | Where do I put the base of a decorative prop? | Place a small sprite on a noise triangle, keeping world Y vertical. |
| Align to surface | How should an object follow a slope? | Align the local up axis to the hit normal and preserve the requested heading projected onto the surface. Define a fallback tangent for a degenerate heading. |
| Require supported footprint | Can a character safely stand on this crate? | Check clearance and support across the base with configurable gap and slope tolerances. A center ray can hit a bridge while half the base hangs over an edge. Four corners can also miss a hole in the middle. For the v1 box/heightfield case evaluate intersected triangles and support boundaries; report unsupported geometry if the solver cannot certify the footprint. |

Make the selected support layer explicit. Clicking a deck can place a crate on it; aiming through the underpass can place it on the terrain at the same X/Z. Optional snapping adjusts the candidate before the final support and overlap checks. A placement tool can display the footprint, support normal and rejection reason without implementing geometry queries a second time.

### Time, queries and collision semantics

| Decision | Proposed v1 behavior | Regression |
| --- | --- | --- |
| Simulation clock | The game owns the tick. The character solver accepts displacement; timers and tweens receive elapsed simulation time. Render interpolation reads previous and current poses. Latch an input edge once if a rendered frame spans multiple ticks. | Replay dash → crouch → jump at several draw rates and after a frame hitch. Compare simulation poses and hit owners tick by tick. Two viewports produce the same event count as one. |
| Mutation visibility | Queries see completed writes in call order. Query results carry value snapshots and generation-checked handles. Collect collision events before dispatch so a handler can remove an enemy safely. | Kill two enemies during a splash query, remove one in a callback, then reuse a pool slot. The original shot deals damage once to each valid owner. |
| Filtering | Keep render visibility, collision membership, query mask and owner identity independent. Define explicit solid and sensor behavior. A one-sided plane declares its blocking side and a finite edge. | An invisible blocker stops a shot, a visible spark never blocks it, a pickup sensor reports overlap, and a camera obstruction probe ignores its player. |
| Contact response | Publish slope limit, step height, support probe distance, skin tolerance and initial-overlap policy in world units. For a start-inside ray, expose an absent surface normal where no unique face exists. | Test shallow grazing, a capsule spawning inside a prop, diagonal box corners, nearly coplanar triangles, and touching a deck underside while crouched. |
| Moving geometry | For v1, setTransform updates subsequent queries immediately and represents teleportation between poses. Continuous moving-platform transport needs a separate swept-motion contract specifying rider displacement and crush handling. | Moving a static prop and raycasting it in the same tick succeeds. Reserve elevator/rider tests for the moving-platform milestone. |

### Authored data, tooling and portability

- **Save and reload.** Persist authored object IDs, asset references, gameplay state, poses and terrain recipe versions or baked samples. Recreate runtime handles on load. Use explicit authored IDs for anything referenced across saves. A hot reload that fails validation keeps the last working geometry and shader together. Test two crates sharing an asset across a removal, reload and save round trip.
- **Depth and asset conventions.** Decide sRGB handling for colors, linear sampling for data, alpha cutoff, atlas padding, filtering and transparent sort ties. Include a pixel-art duck with transparent borders and a thin stack slice in fixtures. Capture near-plane, extreme camera pitch, high-DPI and resized offscreen views before fixing defaults.
- **Debugging.** Provide opt-in draws for actual collider bounds, feet and pivots, support normals, swept volume and nearest hit. Include instance/owner ID and query mask in the inspector. Instrument broad-phase candidates, narrow-phase checks, submitted triangles, draw calls and transient allocations so a missed shot and a slow shot are both diagnosable.
- **Repeatability.** State the supported numeric range and precision. Make stable hit ties and fixed-tick replays testable on a specified runtime. Use baked terrain samples in cross-platform fixtures. Bit-exact network lockstep and very large worlds need independent qualification.
- **Feature sequencing.** The first public example should prove object identity, units, query timing, transform agreement and state restoration. Placement policy, persistence and inspector outputs get standalone fixtures before claiming support. Dynamic physics, hierarchy, navigation and a graphical level editor remain separate milestones with their own user stories. A useful early navigation test is whether an enemy whose target is on the bridge can distinguish that level from the underpass; pathfinding ownership belongs in a later decision.

## Product and maintenance decisions for Tua features

These questions apply to 3D and to future helpers such as audio, dialogue or animation. Record the answers alongside the feature proposal. Use the smallest experiment that would change an API decision before implementing the expensive parts.

| Question | Decision proposed for 3D | Evidence that could change it |
| --- | --- | --- |
| Who needs this upstream? | Serve a LÖVE developer adding a little spatial gameplay to an existing Tua game. The first supported workflow is placing, drawing and picking an object. | Give the API to a second author building a fixed-camera room with clickable props. If that author needs shooter concepts or copies arena internals, revise the boundary. |
| What makes the helper worth bundling? | Bundle the parts where a shared contract prevents real errors: units, projection, transforms, queries, depth and typed asset integration. Keep weapon design, AI and player comfort preferences in examples or game code. | Compare a short ordinary library example with the bundled version. Identify what the compiler, editor or packaging actually improves. Keep a library-only implementation viable for ideas still changing. |
| Can someone learn it unaided? | Provide three independently runnable examples: draw and pick one box, add a sprite over uneven ground, then move a character through cover. Each starts with a visible result and introduces one concept. | Deferred follow-up: from a fresh checkout, ask someone unfamiliar with the proposal to place a crate on the bridge. Record where they get stuck, what they expect autocomplete to find, and whether diagnostics let them recover. Use the result to choose names and defaults. |
| Can an existing game adopt only one part? | Support camera math and collision queries without a GPU or ECS. Allow games to draw their own meshes and use their own simulation, input and asset ownership. Document transferring values across that boundary. | Run a headless placement test, a custom-renderer example and an ordinary 2D project. Compare unused runtime output, build time and editor startup against the same revision without the feature. |
| Can the player comfortably use the showcase? | Bind actions separately from keys. Expose sensitivity, invert-Y and FOV in the example; make hold/toggle crouch and reduced camera motion possible. Express dash readiness with text or shape as well as color. Ground clearance continues to work at every presentation setting. | Complete the bridge route with rebound controls and toggle crouch. Verify reduced-motion settings preserve aiming, cooldown and collision behavior. Treat controller and touch support as separately tested input mappings. |
| What does every additional supported target cost? | Publish separate support statements for the CLI/editor platform, the LÖVE runtime and the graphics backend. A packaged VSIX establishes editor availability; 3D needs its own real-render, input and resize evidence on that platform. | Record hardware, driver/backend, runtime version, DPI mode and test coverage. Keep pure spatial tests in routine CI and schedule real-GPU fixtures on available hosts. Record untested combinations explicitly. |
| Can we afford to maintain and change it? | Identify maintainers for public contracts, runtime, editor/tooling, and release evidence before stabilization. Estimate those workstreams separately, including docs, GPU test access and ongoing compatibility work. | If ownership or testing capacity is missing for a slice, ship a smaller experimental slice. Use the existing contribution process for major product decisions. [Contributing](https://github.com/Kyonru/tua-lang/blob/main/CONTRIBUTING.md) |
| What survives an upgrade? | Track source compatibility, behavioral defaults and authored-data formats separately. A change to camera FOV, collider pivot or heightfield triangulation can break an existing game even when it still compiles. Label preview examples by the minimum Tua release. | Build the previous tagged example against the candidate, open an earlier saved fixture and compare its camera projection, support contacts and visible frame. Publish a migration recipe or preserve the old behavior where appropriate. [Release conventions](../../project/releases.md) |
| How does a user recover from a failure? | Make errors actionable at the owning layer. For an invalid stack sheet show its dimensions and expected layout. For unavailable depth support report the failed capability. Provide a minimal reproduction scene and opt-in debug information. | Ask another developer to diagnose one bad asset and one rendering failure using the public instructions. Include versions and backend metadata in a sanitized support bundle. [Support workflow](https://github.com/Kyonru/tua-lang/blob/main/SUPPORT.md) |
| Can someone redistribute the example? | Inventory runtime code, shaders, art, fonts and example fixtures. Record their origin, redistribution terms and required attribution before choosing what ships with Tua. Prefer redistributable minimal art in upstream examples; the game can supply its own assets. | Produce a clean offline package with its license notices, then launch it without the SDK, repository, editor or a network connection. |

### Decisions by release stage

**Before the vertical slice:** write down the target author, the first task they should finish, the technical risk being tested and an explicit exclusion list. For 3D, the slice should prove a box and duck can be rendered, picked and partially occluded with one consistent transform. Capture baseline build/runtime measurements and identify who can run the GPU test.

**Before calling the API stable:** test a second use case, assess accessibility of the example, inspect failure messages, replay the compatibility fixture and review the cost of maintaining each public method. Give experimental APIs an explicit status so examples on the documentation site's main branch are distinguishable from features in the installed release.

**After release:** use voluntary issue reports, example reproductions and migration feedback to identify the next improvement. Track repeated failure modes such as reversed axes, missing depth attachments or misaligned sprite pivots. Prefer fixing the default, diagnostic or example before adding another option. Reopen a design decision when the evidence changes; record the rationale and the release it affects.

## Review and implementation handoff

1. **Agree on the smallest public contract.** Compile the box/duck example, the three authoring examples above, one typed hit handler and one intentionally invalid use of each API. Review inferred handles, optional hits, argument units, lifetime errors and editor completions together.
2. **Land a headless runtime and an independent GPU sample.** Test the same sampled points, ray distances and normals through each backend. For CPU/GPU comparisons, choose a world-unit tolerance scaled to the scene and a one-pixel allowance at rasterized edges. Record the chosen numbers before approving the fixture. Compare g3d's basic perspective scene to check handedness, FOV and transform order.
3. **Migrate one playable route.** Launch the candidate from VS Code, walk beneath the bridge, climb a ramp, dash into a slide, jump to ground, jump onto both crates and fire all three weapons at cover. Run it in first person, repeat in shoulder view, and aim from overhead. Attach input traces, representative frames and allocation/frame-time measurements.
4. **Qualify build and recovery.** Run the five existing emitted-Lua suites (`arena_motion`, `arena_bridge`, `arena_terrain`, `arena_weapons`, `arena_billboards`). Add packaged-start, camera switch, stack occlusion, resize/high-DPI and resource-reload cases. Verify the legacy Tua run entry during migration. Pin the upstream candidate revision for reproducible game builds and record a tested fallback.
5. **Approve release with evidence.** Decide the baseline host, blended-transparency limitations and supported desktop backends explicitly. Record which targets passed and which remain experimental. Publish the example, showcase route and compatibility notes alongside the result.

### Arena integration progress

Spatial queries now accept named collision layer masks, a single live instance exclusion, and an ignored game owner. Capsule sweeps and standing clearance cover upright boxes and closed ramps, including yaw. Sphere sweeps and multi-hit sphere overlaps cover both shapes at any rotation. Ray and volume contacts report the instance, layer and owner. Placements have independent visibility and collision flags. The battery stack in the Scene3D example uses an invisible box for picking and beacon support. Sensors are opt-in per query and ordinary movement skips them. Sampled terrain participates in all four volume queries, including the outside footprint edges. The shoulder camera uses one sphere sweep across terrain and props. Mirrored ramp-to-ground toe fixtures check the first obstruction at five placements each. Sphere queries also support finite planes at any rotation, and upright capsules support horizontal planes, including one-way platforms. Controller seam traversal remains a separate movement gate. [Query API](../../features/experimental-3d/scene3d.md)

Placed boxes, planes and ramps now return handles with `setTransform`. A successful update changes picking, collision geometry and subsequent draws together. World removal invalidates the handle, and releasing a world invalidates its remaining handles. The CPU fixture exercises invalid transforms and stale handles, the editor fixture checks completion, and the native depth fixture checks pixels after replacement and removal. [Placement and lifetime guide](../../features/experimental-3d/scene3d.md)

Game revision `a0bd4fc` packages scripted arena gameplay and a separate renderer stress workload. On an M3 Max, instancing the 256 painted effects reduced mean stress draws from 291 to 36. Across three trials the highest p95 frame time was 3.092 ms for stress and 2.731 ms for gameplay. Current qualification focuses on macOS. The Windows reference is deferred. A handheld CPU probe can supply additional low-end measurements where its firmware can run LÖVE.

Windmill Lane now exercises retained upright billboard batches, camera-frustum tests for compound props, and dynamic strokes that share draws across tints. Static batches upload card vertices once and orient them in the vertex shader. The optional cell size is an authoring and profiling choice. This follows the spatial subdivision used for repeated meshes in [Godot’s MultiMesh guidance](https://docs.godotengine.org/en/stable/tutorials/performance/using_multimesh.html).

On one RG35XX Plus (Mali-G31, KNULLI, LÖVE 11.5), median frame time for the same starting view fell from 63.36 to 15.68 ms in daylight and from 82.11 to 29.85 ms in rain. Rainy riding fell from 92.89 to 28.82 ms. Wet p90 frame times remained near 40 ms. A separate stationary ablation reduced median rain time from 30.39 to 19.98 ms by suppressing drop and splash drawing while keeping their simulation running. Windmill Lane subsequently adopted instanced precipitation and a depth-tested full-resolution sky. Five handheld rendering experiments now cover spatial chunks, distant grove sprites, sky overdraw, opaque wall occlusion and room traversal. In the dense four-room fixture, portal traversal reduced median frame time from 26.53 to 16.73 ms. Wall and portal visibility remain opt-in research for authored interiors. The [rendering plan](precipitation-and-gradient-fog.md) records the routes, image checks, frame-time tails and limits on generalizing those results.

The [lighting study](lighting.md) explores directional sunlight, projected shadows, ambient occlusion and cloud shafts. It records the Windmill Lane prototype and the acceptance checks for a reusable lighting API.

The opt-in arena build at game commit `7924b5e` on `experiment/sprite-arena` uses Scene3D for perspective and orthographic projection, crosshair rays, and box queries against the deck and crates. First person, shoulder and overhead render the same simulation through the arena room shader and billboard pass. At game commit `ce0d08e`, the opt-in build also uses retained Scene3D wedges for both ramps. The survey draws and picks the wedges, and gameplay queries their normals for downhill grade and their faces for projectile cover. The arena owns the heightfield, room shader and point-foot controller. The packaged three-camera replay passed on Tua `f14ac7d8`.

The movement baseline is runnable from the game repository. After a normal build, `lua tests/arena_route.lua` replays a continuous input trace through the underpass, both crates, ramp and deck. It checks the fall off the deck, dash-to-slide carry, jump and cooldown. Headless runs at 30, 60 and 120 Hz split updates at the recorded input edges. In the opt-in build, `python3 scripts/arena_survey/run.py --check-views` also runs native LÖVE through the gameplay callbacks. It checks ten poses per camera before and after drawing and exercises all three weapons. These results establish a point-foot reference for contact migration.

The game author approved the placement API after the bridge walkthrough. The immediate authoring priority is the [worked placement and picking guide](../../features/experimental-3d/scene3d.md). Independent first-use observation is deferred. Keep the [observer sheet](bridge-session.md) for a future study and use the arena replay for compatibility as implementation continues.

The opt-in controller now samples crate and deck tops with downward Scene3D rays and the deck underside with an upward ray. The same retained boxes supply projectile cover. This integration assumes the arena’s single deck, flat underpass floor and floor-mounted crates. Boundary checks cover step height, standing and crouched head clearance, and ramp/deck seams. The native replay passed ten checkpoints and all three weapons in each camera view. Qualify capsule corner clearance and swept movement separately, recording intentional differences from the baseline. Frame-time and allocation measurements and packaged cross-platform checks remain open.

The arena's headless route includes a capsule clearance probe. At the trial radius of 0.4 world units (the current room-wall inset), the capsule overlaps a retained box on 65 of 1,419 sampled ticks at 120 Hz. Sixteen occur on approach to the first crate, four on approach to the deck, 39 while landing beside the deck, and six in the approach to the downhill slide checkpoint. Use the deck exit and first crate jump to compare candidate movement responses. Game commit `28f4aae` also checks straight segments between consecutive recorded feet positions at the tick’s chosen stance. Both endpoints clear all boxes on two segments that still penetrate: the crate at tick 554 and the deck at tick 865. These are regression cases for the future solver. The probe supplies no collision response. Actual swept movement and ramp or terrain capsule clearance still need separate qualification.

Packaging check for Tua `2a4a24c3`: on macOS 26.6.1 with LÖVE 11.5, a disposable copy of the Scene3D example completed its solid draw callback from a standalone `.love` archive. The callback wrapper exited after drawing the battery stack and beacon. The archive contained the sample atlas, falling helper and Scene3D runtime. Repackaging with a plain entry point and the feature still enabled omitted the Scene3D runtime. Game commit `b4ad453` also packages the arena and replay harness together. On the same host, that archive passed ten rendered route checkpoints and fired all three weapons in each of the three camera views. Windows and Linux remain to be qualified.

Windmill Lane and Zombie Arena share the optional [interactive water surface](../../features/experimental-3d/scene3d.md#interactive-water-and-walking-wakes). Each actor owns its wake emitter. Both the solid renderer and the arena room shader consume the same wave state.

The sampled-terrain slice now uses one Scene3D field for surface grades, footprint extrema, ray intersections, retained wireframe and solid triangles. The arena survey draws and picks the retained field. Gameplay uses its world heights and corners for motion and shader depth. The 17 × 17 baked PGM remains the independent test oracle. Cylinder segment queries and custom depth passes also run in the arena. The point-foot controller remains the movement reference for the upcoming clearance decision.

A radius comparison on the same point-foot trace found strict deck/crate penetration on 16 ticks at radius 0.15, 19 at 0.25, and 65 at 0.40, out of 1,419. Each radius had two penetrations between clear endpoints. The arena offers both behaviors. Forgiving clearance is the default. F toggles physical clearance against the crates and deck using a swept 0.4-unit capsule. Terrain and ramps still use the existing ground controller. Treat the recorded crate jumps, deck exit and dash-to-slide route as acceptance cases for any controller replacement. A generic volume sweep can report those contacts without forcing a hard stop on the arena player. These counts measure geometry only; they do not predict how a collision response changes the rest of the route.

Game commit `fa0bea3` added pause-screen settings for reduced speed effects, hold/toggle crouch, horizontal FOV, mouse sensitivity and inverted vertical aim. On macOS the packaged arena passed its ten movement checkpoints and fired all three weapons in first person, shoulder and overhead views. A fourth run replayed the shoulder route with toggle crouch and reduced motion. It checked a fixed user-selected lens throughout the route, zero blur/vignette submissions and the changed mouse response. This qualifies the tested keyboard/mouse settings for the current session. Custom action bindings, persistence across launches and other input devices remain open.

## Implementation sequence and exit criteria

| Milestone | Tua work | Evidence required to proceed |
| --- | --- | --- |
| 0. Baseline and API fixtures | Capture the arena's current movement and weapon regressions, screenshots, map samples, frame costs and allocations on a named host. Draft compiling contract fixtures for the examples above. Lock coordinate and ray conventions. | Repeatable scenes for a bridge, stairs made from boxes, a terrain seam, overlapping sprites and a switchable camera. Version the reference data and identify any intentional differences. |
| 1. Spatial core and cameras | Implement headless transforms, project/unproject, heightfield sampling, ray and capsule queries. Register a minimal typed opt-in module. | Property checks for both projections, viewport offsets, parallel rays, embedded starts, seam hits, over/under traversal, head clearance and thin-cover tunneling. Type-check valid and invalid calls and execute emitted Lua. |
| 2. Depth renderer and assets | Add static geometry, reusable mesh buffers, clipped billboards, primitive painting and sprite stacks. Integrate existing image/quad/shader asset handling. | LÖVE readback fixtures prove a deck clips only covered pixels of a duck, ring and stack. Verify HUD state restoration after success and error, two viewports, resize and reload. |
| 3. Tua authoring and distribution | Add runnable feature examples, docs, CLI packaging, LSP completions/signatures and documented errors. Package a standalone example from a clean checkout. | Verify unused-runtime absence, local shadowing, runtime replacement, transitive asset inclusion, shader failure diagnostics and cold launch without a source tree. |
| 4. Arena integration on an alternate run configuration | Move the existing map and camera behind adapters, then port actors, weapon impacts, spatial movement queries and the 2D HUD boundary. Keep the current run configuration available during comparison. | Pass the five arena suites against the candidate backend. Add view-switch and sprite-stack fixtures. Repeat the baseline playthrough and verify distances, dash recharge, crouch clearance, slides, shot occlusion and HUD aim. |
| 5. Release candidate and cutover | Freeze public signatures, run the performance and platform matrix, publish upgrade notes and build the game against the release candidate. | Promote the new arena config after parity and budget review. Remove the old renderer only after the fallback period and a verified packaged build. |

After milestone 2, qualify static model imports in order: embedded GLB, external-resource glTF, OBJ, then opt-in FBX conversion. Each format earns support through the packaged crate exercise above. The base renderer and arena release can proceed independently. After static GLB placement passes, qualify node animation with the hinged crate, then skeletal playback with two instances of one zombie model. Qualify animated FBX after both the converter and GLB playback pass the same rig fixture. These follow-ons have no assigned release date.

**Upstream landing points.** Model the entry in `crates/tua-core/src/builtin_module.rs` and runtime delivery in `crates/tua-core/src/bundled_runtime.rs` on the existing camera. Put Lua runtime implementation under `vendor/runtime/`. Keep public types, signatures, diagnostics and IDE facts in shared core analysis. The CLI owns artifact copying and packaging. The LSP consumes core facts. Check helper-present and helper-absent emission in core, packaging in CLI integration tests, and completions/hover against the same feature fixture. Add a focused page under `docs/`, a runnable example under `examples/features/src/`, and refresh the generated language contract when the API ships. [Compiler architecture](../../project/architecture.md) · [Camera behavior](../../features/camera.md) · [Module conventions](../../luau-and-lua/modules.md)

**Game cutover map.** First replace projection and drawing in `src/game/sprite_arena.tua` and `src/world/billboards.tua`. Next convert the samples in `arena_terrain.tua` and placements in `arena_bridge.tua` into retained geometry, then replace duplicate ray tests in `arena_weapons.tua`. Move `arena_motion.tua` onto capsule contacts after parity tests for the current point-foot controller. An actual capsule changes corner clearance; tune against recorded routes. Introduce a stack asset and draw the same encounter in first-person, shoulder and top-down views. Finally route a catalogue weapon through the existing pooled projectile and attack snapshot so damage, statuses and visual effects share the game's authoritative combat data. Separate this gameplay change from renderer parity commits.

### Current macOS candidate

Game `e3ca768` was qualified with Tua `013e4ca8`. The standard Zombie Arena configuration exposes first person, shoulder (V) and overhead (hold Tab). Pause and press G to compare the room shader with Scene3D solid drawing. Both consume the same simulation. The solid pass draws the retained room, two instances of one imported crate mesh, the battery stack on the first crate, live actors and projectile effects. Both crates retain their original walkable colliders.

Slot 4 runs the catalogue Firebolt through the projectile pool, indexed swept-sphere actor queries, retained world collision, ECS damage and burning. The regression checks four direct damage, four half-damage ticks, attack attribution, cover, target removal by another weapon, restart, and one impact submitted to each rendering path without another damage event. The packaged regressions passed in LÖVE's LuaJIT. The game passed 205 typed tests and the continuous movement route at 30, 60 and 120 Hz. The candidate's solid-renderer pixels and frame times are still unverified. Earlier Mac timing in this plan belongs to a different build.

The shoulder camera keeps its full 0.12-unit radius against the room walls and ceiling at grazing angles. Focus loss pauses the session until explicit resume. Reload and quit release the solid world, effect stack and depth pass. Lua and LuaJIT regressions verify teardown, repeated release and rebuilding a view. A LuaJIT allocation-failure fixture checks that a failed effect-stack resize frees its partial allocation and preserves the working buffers.

Open the standalone `arena-route.love` with LÖVE in a macOS graphics session. The replay writes `arena-route.txt` under the LÖVE save identity `tua-arena-route`. All seven camera/settings runs reached their ten checkpoints using the packaged callbacks with graphics calls stubbed. In the development session the native pixel fixture, replay and both benchmark processes each received SIGABRT before writing a report. Run the benchmark archive twice with the same LÖVE executable, once with `--arena` and once with `--arena-solid`. The two reports have distinct filenames. Keep the physical framebuffer at 1280×720 and record the machine and power mode for comparison. The game survey README includes both packaging commands.

Game `f2b87cc` uses `SceneStaticModel:fitBox` at setup to align each visual to its authored collider, including models with a different pivot. Its game suite passed 205 tests and its solid submission check verified the crate placements in three views. The model package fixtures cover multi-part bounds, unused vertices, flat meshes and a rotated, nonuniform fit. Animated models expose clip names and durations. The two-zombie example now reads each player's playback state directly when handling pause and resume.

The [scenario evaluation](evaluation.md) records the freight-yard, crowd, asset and combat exercises, compares authoring costs with Godot, and prioritizes the gaps for this game.

### Remaining release work

| Work | Who or what it needs | Completion evidence |
| --- | --- | --- |
| Run the native replay, pixel fixture and compare rendering costs | A working macOS graphics session | Collect `arena-route.txt`, `scene3d-readback.txt` and both renderer benchmark reports from the same candidate, hardware, framebuffer and power mode. |
| Promote the default renderer | Game author, after native results | Review visual parity, movement feel and frame budget, then decide whether to change the default. |

### Completed qualification

| Area | Candidate evidence |
| --- | --- |
| CLI and editor | The package audit checks unused-runtime omission, local shadows, runtime replacement and transitive module/image inclusion. The shader fixtures cover mapped source errors, include dependencies and retaining a working shader after setup fails. Editor placement honors optional hits and returns world methods. |
| Upgrade | The latest tag before the preview, `v0.12.0`, has no Scene3D API. `scripts/check-scene3d-upgrade.py` packaged the original solid preview at `2a4a24c3` against the candidate and ran its unchanged camera, picking, clipping and bridge-contact assertions in LÖVE's LuaJIT. |
| Mesh and model import | `scripts/check-scene3d-models.py` compares all 12 crate triangles across packaged GLB, external glTF, OBJ and opt-in FBX, including winding, normals, UVs and texture bytes. Changing only the glTF texture replaced the packaged image. A binary FBX with an embedded texture also packaged locally and loaded 7,104 triangles in LÖVE's LuaJIT. The arena archive includes the static model helper and omits the animation helper. Removing the last model reference produced a 2D archive containing only main.lua in both separate-output and in-place configurations. Restoring the reference restored the model. |
| Animation | The GLB and FBX versions of the reference rig passed the same shared-mesh, hinge, weighted joint, pause, seek, loop and release checks in packaged LuaJIT. The hinged example places a rotated crate on a deck. The two-zombie example exercises actual update, draw and input callbacks, including pausing the attacker while the walker continues. |
| Pixels and gameplay | Apple's software OpenGL renderer read back both texture colors and billboard occlusion in perspective and orthographic projections in both draw orders. The native LÖVE suite is packaged as `scene3d-readback.love`. The arena passed 205 typed tests, the 30/60/120 Hz movement route and seven packaged callback runs with graphics calls stubbed. Native hardware timings and the full-suite pixel report remain open. |

Build the native pixel fixture from the framework checkout with `python3 scripts/check-scene3d-upgrade.py --tua target/release/tua --readback-package dist/scene3d-readback.love`. Open the archive in LÖVE on the test Mac. It records the result and renderer in the save identity `tua-scene3d-readback`. The standalone examples are `examples/3d/scene3d-model`, `examples/3d/scene3d-animation` and `examples/3d/scene3d-actors`.

## Input to collect from the game author

Keep this list for asynchronous review. Continue implementation and headless qualification while device access or play feedback is pending.

| When | Input or action | Current working choice |
| --- | --- | --- |
| Next Mac play session | In Physical cover mode, walk off the deck, dash onto each ramp and jump while carrying momentum. Report any unexpected snag or extra grounded frame. | Forgiving remains the default. Physical follows rounded cover by up to 0.25 world units. |
| Next Mac play session | Pause and press G, then inspect the battery behind cover in all three views. Report any missing slices, aim drift or unexpected clipping, including after resize. | Keep the room shader as the initial renderer until native readback and playthrough pass on the candidate. |
| Next Mac play session | Compare grazing head and foot shots with both pause-menu hitboxes and flag any surprising hits. | Both shapes are selectable. Cylinder remains the initial selection. |
| When the RG35XX Plus is ready | Supply the firmware and transfer or launch method, then run the packaged probe if LÖVE is available. | Supplementary low-end CPU evidence. macOS is the active release target. |
| When a macOS graphics session is available | Open the packaged replay and pixel fixture, then collect the room-shader and solid gameplay benchmark reports. | Headless gameplay, scene submission and archive checks passed. The native benchmark aborted before its first report in the development session. |
| Before promotion | Review the packaged native replay and performance results, and approve changing the default arena backend or publishing a release. | Keep the candidate opt-in and commits local. |

Independent first-use observation and the Windows hardware gate are explicitly deferred. Revisit them when the author reopens those targets.

The freight yard now exercises live route selection, carried passengers, ceiling clearance and sensor transitions. The animated-actor example blends between walking and attacking. The game repository supplies a portable macOS qualification kit for the outstanding native measurements. [Scenario results and remaining scope](evaluation.md)

## Production qualification

- **Correctness.** Run deterministic CPU fixtures in emitted Lua and LuaJIT, then real LÖVE GPU fixtures for the same scenes. Exercise pause, focus loss, restart, world disposal and reload. Reject NaN positions, degenerate colliders, invalid lenses, malformed slice layouts and sample-count mismatches at public boundaries. Document tolerances and deterministic tie rules.
- **Performance.** Target 60 Hz at 1280×720 on macOS and record actual hardware, renderer, power mode and physical framebuffer. Use the available Mac as a reference and keep query allocations and frame times visible when designing for slower hosts. The RG35XX Plus is a supplementary CPU test if its installed firmware can run the probe. Its results qualify the measured workload only. Defer the previously selected Windows Iris Xe hardware gate until Windows testing resumes. Measure p50/p95/p99 frame and simulation time separately, plus draw calls, upload bytes and steady-state allocations. Use identical camera paths and random seeds. Include the current arena and a stress scene with 128 actors, 256 shots/effects and 32 sixteen-slice stacks. Record hardware, graphics backend, JIT mode, warm-up, sample duration and repeated runs. Set CPU/GPU sub-budgets from milestone 0. Treat sustained frame misses, unbounded allocation growth and repeated static geometry uploads as release blockers.
- **Compatibility.** Start with the game's `love11-luajit` target and its JIT-disabled configuration. Exercise JIT-enabled desktop LuaJIT, supported macOS/Windows/Linux graphics paths, and packaged execution before advertising support on each platform. Check a plain 2D project for identical runtime inventory and a mixed project for correct restoration of graphics state. Qualify other targets separately.
- **Operations.** Preserve the last working shader/resources on failed hot reload. Expose opt-in renderer counters and query timing for diagnosis. Document resource ownership, supported material modes and a minimal troubleshooting scene. Give each expensive compiler analysis/build phase its own profiler span and measure editor latency before and after enabling the module.
- **Release decision.** Publish the runnable example, public API reference, test matrix and measurements together. Record known limits, including transparency ordering and supported collision shapes. A passing game demo is one acceptance fixture. Production readiness also requires clean packaging, recovery tests, editor contracts and repeatable performance on the claimed targets.

## First implementation slice

Make a box, an upright duck and a perspective camera work in a standalone Tua feature example. Verify a screen-center ray hits the box, half the duck disappears behind it, the HUD draws afterward, and removing the last `Scene3D` reference removes its runtime and shaders from a clean build. That one slice exercises the most expensive architectural decisions before expanding the public surface.

The [scene authoring sequence](authoring.md) turns the City, Plants, Mugs and Windmill exercises into cross-demo API work with runnable acceptance prompts.
