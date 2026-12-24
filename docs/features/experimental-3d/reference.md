---
icon: lucide/book-open
---

# Scene3D API reference

Use `Scene3D` directly in typed code with `enabled = true` in the `[scene3d]` section of
`tua.toml`. Ordinary Lua imports `require("tuascene3d")`. A 2D build can omit
the runtime. Use literal factory or method references so the bundler can see
optional model, foliage, water and particle dependencies.

**Looking up a miss?** World raycasts, sweeps and support probes return `nil`.
A sphere overlap returns an empty array. A heightfield ray that misses returns
`math.huge`. A camera screen ray always describes a direction; query the world
to find out what it hits.

Calls below use a dot for module factories and a colon for methods on a returned
object. A trailing `?` marks an optional argument or a nullable result.
Distances are world units, angles are radians, time is seconds, and screen
coordinates are logical pixels. See [Options and results](records/index.md) for the
fields of each named record.

Typed Tua code can use `ScenePoint`, `SceneWorld`, `SceneCharacter`,
`SceneCapsuleContact`, `SceneMeshAsset`, `SceneMeshPose`, and `SceneMeshVertex`
as built-in annotations. For example, `local world: SceneWorld = Scene3D.world()`
uses the same world contract as inference.

| I have… | Look up… |
| --- | --- |
| A world or a placement | [Place, transform, remove and query objects](#sceneworld) · [Query filters](records/queries.md#scenequeryfilter) · [Ray hits](records/queries.md#scenehit) |
| A camera or a draw callback | [Camera](#scenecamera) · [Frame submissions](#sceneframe) · [Fog profile](records/rendering.md#scenefogprofile) · [Screen passes](#screen-passes) |
| A player or a pickup | [Character movement, sensors and projectile targets](#movement-and-queries) · [Motion results](records/queries.md#scenecapsulemotion) |
| Ground or water | [Height samples, waves and wake emitters](#terrain-and-water) |
| Art to place or animate | [Painting and batches](#billboards-and-painting) · [Models and playback](#models-and-playback) · [Daylight materials](records/rendering.md#scenedaylightmaterial) |
| A particle effect | [Emitter and field handles](#particles) · [CPU burst layers](records/rendering.md#sceneparticlelayer) · [GPU field options](records/rendering.md#sceneparticlefieldoptions) |
| A source asset or map | [Importer options and generated APIs](#asset-pipelines-and-authored-levels) |

## Module factories

| Call | Result | Use |
| --- | --- | --- |
| `Scene3D.heightfield(grid: SceneHeightGrid, heights: { number }\|SceneHeightSampler)` | [`SceneHeightfield`](#sceneheightfield) | Copy the corner heights or sample the callback at construction; X advances first. |
| `Scene3D.heightmap(image: string\|ImageData\|SceneHeightRaster, settings: SceneHeightmapSettings)` | [`SceneHeightfield`](#sceneheightfield) | Read a grayscale height image, one corner per pixel, with optional terraces. |
| `Scene3D.groundMesh(field: SceneHeightfield, style: SceneGroundStyle)` | [`SceneMeshAsset`](#scenemeshasset) | Draw a heightfield as flat-colored facets by height band, slope, painted image and speckle. The mesh owns its palette texture. |
| `Scene3D.world(options: SceneWorldOptions?)` | [`SceneWorld`](#sceneworld) | Owns placements, queries and rendering. Enable daylight for retained models and CPU emitters. |
| `Scene3D.camera(options: SceneOrthoOptions\|ScenePerspectiveOptions)` | [`SceneCamera`](#scenecamera) | Choose vertical span (orthographic) or vertical FOV (perspective). |
| `Scene3D.indexedMesh(image: Image\|Canvas, vertices: { SceneMeshVertex }, indices: { number }, opaque: boolean?, dynamic: boolean?)` | [`SceneMeshAsset`](#scenemeshasset) | Use one-based triangle indices. The mesh borrows its texture. Opaque ignores texture alpha. Dynamic retains vertices for pose uploads. |
| `Scene3D.adoptMesh(buffer: Mesh, extent: ScenePoint)` | [`SceneMeshAsset`](#scenemeshasset) | Transfer a triangle mesh with float position (3), UV (2) and normal (3). Extent is the maximum absolute local coordinate on each axis. |
| `Scene3D.foliageMaterial(spec: SceneFoliageSpec)` | [`SceneFoliageMaterial`](records/index.md#opaque-handles) | Borrow the mask and lighting ramp for wind-displaced cutout vegetation. |
| `Scene3D.waterSurface(spec: SceneWaterSpec)` | [`SceneWaterSurface`](#scenewatersurface) | Create an elliptical pond; center.y is water level. Optionally sample a terrain bed and wash the water up its shore. |
| `Scene3D.billboardBatch(image: Image, placements: { SceneBillboardPlacement }, cellSize: number?)` | [`SceneBillboardBatch`](#scenebillboardbatch) | Omit cellSize for one patch; supply a positive size to cull smaller X/Z patches. |
| `Scene3D.lineBatch(style: SceneLineStyle)` | [`SceneLineBatch`](#scenelinebatch) | Create a refillable batch of ribbons sharing a width and tint. |
| `Scene3D.spriteStack(image: Image, layout: SceneStackLayout)` | [`SceneStackAsset`](records/index.md#opaque-handles) | Read an atlas as horizontal slices, bottom first. |
| `Scene3D.directionalSprite(image: Image, layout: SceneDirectionalLayout)` | [`SceneDirectionalAsset`](records/index.md#opaque-handles) | Select atlas views from heading and camera elevation. |
| `Scene3D.billboardArt(paint: fun(p: ScenePainter))` | [`ScenePaintArt`](#scenepaintart) | Record local painter commands once for repeated submissions. |
| `Scene3D.depthPass()` | [`SceneDepthPass`](#scenedepthpass) | Allocate a readable floating-point depth canvas on demand. |
| `Scene3D.effectStack(shaders: { Shader })` | [`SceneEffectStack`](#sceneeffectstack) | Apply shaders in array order after the scene draw. |
| `Scene3D.colliders()` | [`SceneColliders`](#scenecolliders) | Create an independent spatial index for moving projectile targets. |

## World and placement

Retain the placement handle to move or remove it. Releasing a world invalidates its placements. Shared model assets and images remain caller-owned. [Guide](surfaces.md)

### SceneWorld

| Member | Returns | Behavior |
| --- | --- | --- |
| `emit(effect: { SceneParticleLayer }, position: ScenePoint, normal: ScenePoint)` | `number` | Emit a CPU burst in a daylight world. Returns the number spawned within the remaining shared budget. |
| `addParticleField(spec: SceneParticleFieldOptions)` | [`SceneParticleField`](#sceneparticlefield) | Reserve slots for a looping GPU field. |
| `startEmitter(effect: { SceneParticleLayer }, options: SceneEmitterOptions)` | [`SceneParticleEmitter`](#sceneparticleemitter) | Emit CPU particles at a rate in a daylight world. |
| `updateParticles(dt: number)` | — | Advance CPU particles and GPU field clocks once per tick. |
| `sun` | [`SceneDirectionalLight`](#scenedirectionallight) | Available in a daylight world. |
| `setPointLights(lights: { ScenePointLight })` | — | Replace up to four unshadowed lights in a daylight world. An empty array disables them. |
| `addModel(asset: SceneModelAsset\|SceneStaticModel, pose: SceneMeshPose, overrides?: { SceneDaylightMaterial })` | [`SceneModelInstance`](#scenemodelinstance) | Place a shared asset in a daylight world. |
| `remove(instance: SceneInstance\|SceneModelInstance)` | — | Remove one placement from drawing and queries. |
| `release()` | — | Dispose of world-owned resources. |
| `supportCapsule(shape: SceneCapsule, maxDrop: number, maxSlopeAngle: number?, filter: SceneQueryFilter?)` | [`SceneCapsuleSupport?`](records/queries.md#scenecapsulesupport) | Walkable support and downward gap, or nil. |
| `canResizeCapsule(shape: SceneCapsule, height: number, filter: SceneQueryFilter?)` | `boolean` | Test clearance while keeping the feet fixed. |
| `moveCapsule(shape: SceneCapsule, delta: ScenePoint, filter: SceneQueryFilter?, groundFollow: SceneGroundFollow?)` | [`SceneCapsuleMotion`](records/queries.md#scenecapsulemotion) | Return resolved movement without changing the input shape. |
| `overlapCapsule(shape: SceneCapsule, filter: SceneQueryFilter?)` | [`SceneCapsuleContact?`](records/queries.md#scenecapsulecontact) | Deepest penetration, or nil when clear. |
| `sweepSphere(center: ScenePoint, radius: number, delta: ScenePoint, filter: SceneQueryFilter?)` | [`SceneCapsuleContact?`](records/queries.md#scenecapsulecontact) | First blocker along delta, or nil. |
| `overlapSphere(center: ScenePoint, radius: number, filter: SceneQueryFilter?)` | [`{ SceneCapsuleContact }`](records/queries.md#scenecapsulecontact) | All penetrating contacts in placement order; empty array when clear. |
| `monitorSphere(radius: number, filter: SceneQueryFilter?)` | [`SceneSphereMonitor`](#scenespheremonitor) | Poll the returned monitor after moving the observer. |
| `routeCapsule(shape: SceneCapsule, points: { ScenePoint }, links: { { number } }, startId: number, goalId: number, filter: SceneQueryFilter?)` | `{ number }?` | Shortest clear path on supplied links, including both endpoint IDs; nil if disconnected. |
| `sweepCapsule(shape: SceneCapsule, delta: ScenePoint, filter: SceneQueryFilter?)` | [`SceneCapsuleContact?`](records/queries.md#scenecapsulecontact) | First blocker along delta, or nil. |
| `addCharacter(spec: SceneCharacterSpec)` | [`SceneCharacter`](#scenecharacter) | Register an upright capsule at its feet. |
| `addTerrain(field: SceneHeightfield, material: SceneMaterial?, collision: SceneCollisionPlacement?)` | [`SceneInstance`](records/index.md#opaque-handles) | Register the sampled field for drawing and queries. |
| `addBox(spec: SceneSolidPlacement)` | [`ScenePrimitiveInstance`](#sceneprimitiveinstance) | Place a box centered on its bounds. |
| `addPlane(spec: ScenePlanePlacement)` | [`ScenePrimitiveInstance`](#sceneprimitiveinstance) | Place a finite local X/Z rectangle. |
| `addRamp(spec: SceneSolidPlacement)` | [`ScenePrimitiveInstance`](#sceneprimitiveinstance) | Place a wedge rising along local +X. |
| `raycast(ray: SceneRay, maxDistance: SceneRayDistance, filter: SceneQueryFilter?)` | [`SceneHit?`](records/queries.md#scenehit) | Nearest included hit within the inclusive distance; nil on miss. |
| `draw(camera: SceneCamera, mode?: "wireframe"\|"solid", submit: fun?(frame: SceneFrame), target: Canvas?, depthTarget: Canvas?)` | `number?` | With a depth attachment, returns the perspective near distance or orthographic far distance. Otherwise nil. |

### ScenePrimitiveInstance

| Member | Returns | Behavior |
| --- | --- | --- |
| `translateWithRiders(delta: ScenePoint, candidates: { SceneCharacter })` | `number` | Fraction of requested travel completed, including clipping by rider clearance. |
| `setTransform(pose: ScenePlacementTransform)` | — | Change only supplied transform fields. |

### SceneModelInstance

| Member | Returns | Behavior |
| --- | --- | --- |
| `setTransform(pose: SceneMeshPose)` | — | Replace the pose; omitted angles and scale reset to their defaults. |
| `setPosition(position: ScenePoint)` | — | Move the pivot while preserving rotation and scale. |
| `setCastShadow(enabled: boolean)` | — | Let this placement cast sun shadows. Parts with `castShadow = false` stay off. [Guide](surfaces.md#choose-shadow-quality) |

### SceneDirectionalLight

| Member | Returns | Behavior |
| --- | --- | --- |
| `setDirection(rays: ScenePoint)` | — | Set the direction rays travel. |
| `setColor(rgb: { number }, intensity: number?)` | — | Set RGB and intensity. |
| `setShadows(settings: SceneShadowSettings)` | — | Change only the supplied [shadow settings](records/rendering.md#sceneshadowsettings). [Guide](surfaces.md#choose-shadow-quality) |
| `getShadows()` | [`SceneShadowSettings`](records/rendering.md#sceneshadowsettings) | Current settings with every field present. |
| `shadowUpdates` | `number` | Number of completed shadow passes. |

## Camera and frame

Set the viewport before picking. A frame is valid only inside the solid draw callback; submit camera-facing art separately for each view. [Guide](cameras.md)

### SceneCamera

| Member | Returns | Behavior |
| --- | --- | --- |
| `setFog(profile: SceneFogProfile?)` | — | snapshot a three-stop distance palette, or disable it |
| `sphereVisible(center: ScenePoint, radius: number, maxDepth: number?)` | `boolean` | Test a conservative sphere against this view and optional depth limit. |
| `project(position: ScenePoint)` | [`SceneProjection`](records/rendering.md#sceneprojection) | Screen coordinates and forward depth. Behind the perspective eye, x and y are absent. |
| `setFovY(radians: number)` | — | Change perspective lens immediately for drawing and picking. |
| `lookAt(eye: ScenePoint, target: ScenePoint)` | — | Aim from eye toward target in world space. |
| `setProjectionOffset(x: number, y: number)` | — | offset from the viewport center in logical pixels |
| `setViewport(x: number, y: number, width: number, height: number)` | — | Set logical origin and dimensions. |
| `screenRay(x: number, y: number)` | [`SceneRay`](records/queries.md#sceneray) | Ray through the given logical pixel. |
| `setResolution(height: number?)` | — | Draw the solid scene this many pixels tall, from 8 to 4096, with sharp upscaling. `nil` restores full resolution. [Guide](lens.md#draw-the-scene-with-large-pixels) |
| `setTiltShift(settings: SceneTiltShift?)` | — | Copy the settings and blur above and below a sharp screen band. `nil` turns it off. [Guide](lens.md#blur-above-and-below-a-band) |
| `setDepthOfField(settings: SceneDepthOfField?)` | — | Copy the settings and blur by distance from the focus depth. `nil` turns it off. [Guide](lens.md#blur-by-distance) |

### SceneFrame

| Member | Returns | Behavior |
| --- | --- | --- |
| `water(surface: SceneWaterSurface, daylight: number?)` | — | Submit the current water surface. |
| `background(draw: fun())` | — | Draw once behind opaque geometry; see the background callback recipe. |
| `lineBatch(batch: SceneLineBatch)` | — | Submit the filled batch. |
| `billboardBatch(batch: SceneBillboardBatch, maxDepth: number?, sway: SceneBillboardSway?)` | — | Submit visible patches with optional sway. |
| `line3D(from: ScenePoint, to: ScenePoint, style: SceneLineStyle)` | — | Draw a ribbon between world endpoints. |
| `foliage(asset: SceneMeshAsset, pose: SceneMeshPose, material: SceneFoliageMaterial, seconds: number?)` | — | Draw mesh cards with the cutout material. |
| `mesh(asset: SceneMeshAsset, pose: SceneMeshPose, material: SceneRampMaterial?)` | — | Submit local triangles at a world pose. |
| `directional(asset: SceneDirectionalAsset, pose: SceneStackPose, style: SceneBillboardStyle)` | — | Select a sprite view for this camera. |
| `billboardAt(position: ScenePoint, style: ScenePaintStyle, art: ScenePaintArt\|fun(p: ScenePainter))` | — | Place recorded or callback-painted geometry. |
| `stack(asset: SceneStackAsset, pose: SceneStackPose, size: SceneStackSize)` | — | Draw horizontal atlas slices. |
| `billboard(image: Image, position: ScenePoint, style: SceneBillboardStyle)` | — | Place an image at a world anchor. |

## Movement and queries

Use a character handle when the world should own the new pose. A separate collider index uses positive integer IDs and finite segments between endpoints. [Guide](movement.md)

Use `local body: SceneCharacter = world:addCharacter(spec)` to annotate a
character handle. Tua erases annotations from emitted Lua.

### SceneCharacter

| Member | Returns | Behavior |
| --- | --- | --- |
| `shape()` | [`SceneCapsule`](records/queries.md#scenecapsule) | Return a snapshot of the capsule. |
| `move(delta: ScenePoint, grounded: boolean?, filter: SceneQueryFilter?)` | [`SceneCapsuleMotion`](records/queries.md#scenecapsulemotion) | Commit motion to the collider and return contacts. |
| `support(maxDrop: number, filter: SceneQueryFilter?)` | [`SceneCapsuleSupport?`](records/queries.md#scenecapsulesupport) | Walkable support below the feet, or nil. |
| `tryHeight(height: number, filter: SceneQueryFilter?)` | `boolean` | Resize at the feet if clearance permits. Returns success. |
| `place(feet: ScenePoint, filter: SceneQueryFilter?)` | `boolean` | Teleport the feet without sweeping. Returns false, and stays, if the capsule would overlap a solid there. |

### SceneSphereMonitor

| Member | Returns | Behavior |
| --- | --- | --- |
| `update(center: ScenePoint)` | `{ SceneInstance }, { SceneInstance }` | Newly entered handles, then newly exited handles. First poll reports current contacts as entered. |

### SceneColliders

| Member | Returns | Behavior |
| --- | --- | --- |
| `setCapsule(id: number, feet: ScenePoint, radius: number, height: number)` | — | Insert or update a rounded target by ID. |
| `setCylinder(id: number, base: ScenePoint, radius: number, height: number)` | — | Insert or update a flat-ended target by ID. |
| `remove(id: number)` | — | Unregister the ID. |
| `castSphere(start: ScenePoint, finish: ScenePoint, radius: number)` | [`SceneSegmentHit?`](records/queries.md#scenesegmenthit) | First swept-sphere contact in the index; nil on miss. |
| `castSegment(start: ScenePoint, finish: ScenePoint)` | [`SceneSegmentHit?`](records/queries.md#scenesegmenthit) | First segment contact in the index; nil on miss. |

## Terrain and water

Cell indices start at zero; each cell spans four grid corners. Water disturbances and wakes use world X/Z. Advance the surface once per tick, then submit it to each view. [Guide](surfaces.md)

### SceneHeightfield

| Member | Returns | Behavior |
| --- | --- | --- |
| `grid()` | [`SceneHeightGrid`](records/index.md#sceneheightgrid) | A copy of the origin, spacing and cell counts. |
| `surface(x: number, z: number)` | `number, number, number` | Elevation, X slope, Z slope. Outside the footprint, extends the edge plane. |
| `corners(i: number, j: number)` | `number, number, number, number` | Heights at low/low, high/low, low/high, high/high X/Z. |
| `footprintRange(x0: number, z0: number, x1: number, z1: number)` | `number?, number?` | Lowest and highest elevation over the rectangle; nil for invalid coverage. |
| `rayDepth(x: number, y: number, z: number, dx: number, dy: number, dz: number)` | `number` | Parameter along the supplied direction; infinity on miss. |

### SceneWaterSurface

| Member | Returns | Behavior |
| --- | --- | --- |
| `depthAt(x: number, z: number)` | `number` | Depth at X/Z; zero for dry ground. |
| `level(x: number?, z: number?)` | `number` | Current water height, including a shore wash. With a point, includes the swells there. |
| `disturb(x: number, z: number, options: SceneWaterImpulse)` | `boolean` | True when the disturbance is accepted. |
| `wakeEmitter()` | [`SceneWakeEmitter`](#scenewakeemitter) | Create a wake tracker for one moving actor. |
| `update(dt: number, wind: SceneWaterWind?)` | — | Advance waves, optionally with world-space wind. |
| `texture(eye: ScenePoint, daylight: number?)` | `Canvas` | Get the surface canvas for the given eye. |
| `setReflection(panorama: Image?\|Canvas)` | — | Borrow a panorama; omit to clear. |
| `setShore(settings: SceneWaterShore)` | — | Replace the shore settings of water created with them. Omit `waves` for a flat surface. |
| `getShore()` | `SceneWaterShore?` | A copy of the shore settings with defaults filled in; nil without a shore. |
| `setTerrain(field: SceneHeightfield?)` | — | Measure depths over another heightfield, for example after [reshaping the ground](surfaces.md#reshape-the-ground-while-the-game-runs); omit for flat ground one unit down. |
| `release()` | — | Dispose of surface resources. |

### SceneWakeEmitter

| Member | Returns | Behavior |
| --- | --- | --- |
| `move(x: number, feetY: number, z: number, dt: number)` | — | Supply the actor’s feet after movement each tick. |

## Billboards and painting

Paint in local coordinates with X right and Y down. Record geometry during setup; submit it at a world anchor for each view. [Guide](sprites.md)

### ScenePainter

| Member | Returns | Behavior |
| --- | --- | --- |
| `push()` | — | Save painter state. |
| `pop()` | — | Restore saved state. |
| `setColor(r: number, g: number, b: number, a: number?)` | — | Set normalized RGBA. |
| `setLineWidth(width: number)` | — | Set stroke width in local units. |
| `circle(mode: "line"\|"fill", x: number, y: number, radius: number)` | — | Draw an outline or filled disk. |
| `rectangle(mode: "line"\|"fill", x: number, y: number, width: number, height: number)` | — | Draw an outline or filled rectangle. |
| `line(x: number, y: number, endX: number, endY: number)` | — | Stroke one segment. |
| `rotate(radians: number)` | — | Rotate local axes. |
| `translate(x: number, y: number)` | — | Offset local coordinates. |
| `scale(x: number, y: number?)` | — | Scale local coordinates. |

### ScenePaintArt

| Member | Returns | Behavior |
| --- | --- | --- |
| `draw()` | — | draw through the current LÖVE transform and shader |

### SceneBillboardBatch

| Member | Returns | Behavior |
| --- | --- | --- |
| `release()` | — | Release owned resources. |

### SceneLineBatch

| Member | Returns | Behavior |
| --- | --- | --- |
| `clear()` | — | Reset active segments and retain capacity. |
| `add(from: ScenePoint, to: ScenePoint)` | — | Append a world-space segment. |
| `release()` | — | Release owned resources. |

## Models and playback

Load a generated model once. Static draws share geometry. Animated instances keep independent clocks and poses. Release the shared model after its last instance draws. [Guide](models.md)

### SceneMeshAsset

| Member | Returns | Behavior |
| --- | --- | --- |
| `release()` | — | release the mesh after its final draw |

### SceneStaticModel

| Member | Returns | Behavior |
| --- | --- | --- |
| `bounds()` | [`SceneModelBounds`](records/models.md#scenemodelbounds) | Model-space extrema of indexed vertices. |
| `fitBox(box: SceneModelBox)` | [`SceneMeshPose`](records/models.md#scenemeshpose) | Pose fitting the model bounds to a box. |
| `draw(frame: SceneFrame, pose: SceneMeshPose, material: SceneRampMaterial?)` | — | Submit the shared asset at the supplied pose. |
| `release()` | — | Release owned resources. |

### SceneAnimatedModel

| Member | Returns | Behavior |
| --- | --- | --- |
| `clipNames()` | `{ string }` | names in imported clip order |
| `clipDuration(name: string)` | `number?` | seconds, or nil for an unknown clip |
| `instance()` | [`SceneModelPlayer`](#scenemodelplayer) | Create an independent player. |
| `release()` | — | Release owned resources. |

### SceneModelPlayer

| Member | Returns | Behavior |
| --- | --- | --- |
| `transitionTo(clip: string, seconds: number, loop: boolean?)` | — | Blend from the current pose over seconds. |
| `markerCrossings(clip: string, seconds: number)` | `number` | whole crossings during the latest update |
| `playbackState()` | `string` | idle, playing, paused or finished |
| `play(clip: string, loop: boolean?)` | — | Start a named clip. |
| `pause()` | — | Freeze playback. |
| `resume()` | — | Continue paused playback. |
| `seek(seconds: number)` | — | Sample the clip at the requested time. |
| `update(dt: number)` | — | Advance playback once per tick. |
| `draw(frame: SceneFrame, pose: SceneMeshPose)` | — | Submit this pose to the current frame. |

## Particles

Stopping an emitter ends future births. Existing particles continue to age. Releasing a looping field frees its mesh and reserved capacity immediately. [Guide](particles.md)

### SceneParticleEmitter

| Member | Returns | Behavior |
| --- | --- | --- |
| `stop()` | — | Stop future births. |
| `setPosition(position: ScenePoint)` | — | Move the origin for future births. |

### SceneParticleField

| Member | Returns | Behavior |
| --- | --- | --- |
| `setPosition(position: ScenePoint)` | — | Translate the whole field, including live motes. |
| `release()` | — | Return reserved slots to the world. |

## Screen passes

Create a pass once per view. Release it after the final draw. Shaders supplied to an effect stack remain caller-owned. [Guide](rendering.md)

### SceneDepthPass

| Member | Returns | Behavior |
| --- | --- | --- |
| `release()` | — | release the current depth canvas after its last use |
| `render(drawDepth: fun(width: number, height: number))` | `Canvas?` | Owned R32F canvas, or nil if unsupported. |

### SceneEffectStack

| Member | Returns | Behavior |
| --- | --- | --- |
| `release()` | — | release owned buffers after the last draw |
| `draw(drawWorld: fun())` | — | Render the callback, then apply the ordered passes. |

## Asset pipelines and authored levels

| Need | Contract |
| --- | --- |
| Load a static model, fit its pivot or import a rig | [Formats, inputs, generated loader and options](../../tooling/asset-pipelines/index.md#static-scene3d-models). Call the generated module’s `load()` once and keep the returned model. |
| Preserve a named animation clip | [Animated import](../../tooling/asset-pipelines/index.md#animated-scene3d-models). Enable animation in the pipeline options; use the player methods above after loading. |
| Convert an FBX source during the build | [FBX conversion profile and host dependencies](../../tooling/asset-pipelines/index.md#fbx-conversion-preview) |
| Bake props, terrain, entities and routes | [Level manifest, source ownership and inputs](../levels/authoring.md#configure-the-level-importer) |
| Query the bake in game code | [Generated level fields, placements, corner heights and distance-based path sampling](../levels/authoring.md#query-placements-corners-and-paths) |
