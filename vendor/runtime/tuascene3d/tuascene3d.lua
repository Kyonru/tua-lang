-- Experimental static box geometry. World units, Y up, +Z forward.
---@class ScenePoint
---@field x number
---@field y number
---@field z number

---@class SceneMaterial
---@field color? number[] opaque RGB channels in [0, 1]
---@field outlineWidth? number dark face-edge width in world units
---@field ditherLevels? number ordered color levels per channel, integer from 2 to 256

---@class SceneSolidPlacement Place the bounding-box center in world units. Size gives the full width, height and depth. Positive Y points up.
---@field sensor? boolean query as a nonblocking sensor, defaults to false
---@field visible? boolean draw this placement, defaults to true
---@field collision? boolean include this placement in spatial queries, defaults to true
---@field layer? string collision layer name, defaults to "default"
---@field owner? any opaque game identity shared by related placements
---@field center ScenePoint bounding-box center in world units; Y is up
---@field size ScenePoint full extents in world units
---@field material? SceneMaterial shared appearance copied at placement
---@field pitch? number X rotation in radians
---@field yaw? number Y rotation in radians
---@field roll? number Z rotation in radians
---@field scale? ScenePoint positive local-axis size multipliers
---@field color? number[] opaque RGB channels from zero to one

---@class ScenePlanePlacement Finite rectangle in the local X/Z plane.
---@field collisionSide? "both"|"front"|"back" front is local positive Y; defaults to both
---@field sensor? boolean query as a nonblocking sensor, defaults to false
---@field visible? boolean draw this placement, defaults to true
---@field collision? boolean include this placement in spatial queries, defaults to true
---@field layer? string collision layer name, defaults to "default"
---@field owner? any opaque game identity shared by related placements
---@field center ScenePoint
---@field width number full local X extent
---@field depth number full local Z extent
---@field material? SceneMaterial
---@field pitch? number
---@field yaw? number
---@field roll? number
---@field scale? ScenePoint

---@alias SceneRayDistance number Inclusive maximum distance in world units. Zero tests the ray origin.

---@class SceneRay Supply a world-space origin and a nonzero direction. The world normalizes the direction before measuring distance.
---@field origin ScenePoint
---@field direction ScenePoint

---@class SceneInstance

---@class ScenePlacementTransform
---@field center? ScenePoint new world-space bounds center
---@field scale? ScenePoint absolute positive scale on authored dimensions
---@field pitch? number radians
---@field yaw? number radians
---@field roll? number radians

---@class ScenePrimitiveInstance
---@field translateWithRiders fun(self: ScenePrimitiveInstance, delta: ScenePoint, candidates: SceneCharacter[]): number
---@field setTransform fun(self: ScenePrimitiveInstance, pose: ScenePlacementTransform)

---@class SceneHit
---@field instance SceneInstance
---@field sensor boolean true for a sensor contact
---@field owner? any game identity supplied at placement
---@field layer string collision layer name
---@field distance number
---@field point ScenePoint
---@field normal ScenePoint
---@field inside boolean true only when the ray origin is strictly inside the solid

---@class SceneOrthoOptions
---@field projection "orthographic"
---@field span number vertical viewport size in world units

---@class ScenePerspectiveOptions
---@field projection "perspective"
---@field fovY number vertical field of view in radians

---@class SceneProjection
---@field x? number logical screen coordinate when projectable
---@field y? number logical screen coordinate when projectable
---@field depth number signed forward distance
---@field visible boolean inside viewport and clipping range

---@class SceneFogProfile
---@field distanceMode? "forward"|"ground" palette distance along the view or across the XZ plane
---@field density? number optical extinction per world unit at ground level
---@field heightFalloff? number exponential density decay per unit above world Y zero
---@field visibilityRange? number fade scene coverage over the last quarter of this eye distance
---@field startDepth number distance in world units
---@field endDepth number distance in world units
---@field middleDepth? number defaults to halfway between startDepth and endDepth
---@field intensity? number multiplier for stop opacity in [0,1], defaults to one
---@field near number[] RGBA at startDepth
---@field middle number[] RGBA at middleDepth
---@field far number[] RGBA at and beyond endDepth

---@class SceneTiltShift
---@field center? number sharp band position from 0 at the viewport top to 1 at its bottom, defaults to 0.5
---@field width? number sharp band height as a share of the viewport height, defaults to 0.2
---@field falloff? number share of the viewport height over which blur grows to full, defaults to 0.3
---@field blur? number largest blur radius as a share of the viewport height, up to 0.05, defaults to 0.01
---@field angle? number band rotation in radians, defaults to 0

---@class SceneDepthOfField
---@field focus number sharpest distance along the view direction in world units
---@field range? number depth that stays sharp around the focus, defaults to 0
---@field falloff? number depth beyond the sharp range over which blur grows to full, defaults to the focus distance or 1
---@field blur? number largest blur radius as a share of the viewport height, up to 0.05, defaults to 0.01
---@field near? boolean blur surfaces in front of the sharp range, defaults to true

---@class SceneCamera
---@field setResolution fun(self: SceneCamera, height?: number) render solid draws this many pixels tall with sharp upscaling, or nil for full resolution
---@field setTiltShift fun(self: SceneCamera, settings?: SceneTiltShift) blur above and below a sharp screen band, or nil to disable
---@field setDepthOfField fun(self: SceneCamera, settings?: SceneDepthOfField) blur by distance from a focus depth, or nil to disable
---@field setFog fun(self: SceneCamera, profile?: SceneFogProfile) snapshot a three-stop distance palette, or disable it
---@field sphereVisible fun(self: SceneCamera, center: ScenePoint, radius: number, maxDepth?: number): boolean
---@field project fun(self: SceneCamera, position: ScenePoint): SceneProjection
---@field setFovY fun(self: SceneCamera, radians: number)
---@field lookAt fun(self: SceneCamera, eye: ScenePoint, target: ScenePoint)
---@field setProjectionOffset fun(self: SceneCamera, x: number, y: number) offset from the viewport center in logical pixels
---@field setViewport fun(self: SceneCamera, x: number, y: number, width: number, height: number)
---@field screenRay fun(self: SceneCamera, x: number, y: number): SceneRay

---@class SceneBillboardStyle
---@field tipOffset? ScenePoint world displacement of the top edge; feet stay fixed
---@field material? SceneMaterial
---@field height number positive height in world units
---@field anchor? "feet"|"center"
---@field facing? "camera"|"upright"

---@class SceneStackLayout
---@field columns number
---@field rows number
---@field slices number
---@field order? "bottomToTop"

---@class SceneStackPose
---@field position ScenePoint bottom center in world units
---@field yaw? number radians around world Y

---@class SceneStackSize
---@field material? SceneMaterial
---@field width number
---@field depth number
---@field height number

---@class SceneStackAsset

---@class ScenePainter
---@field push fun(self: ScenePainter)
---@field pop fun(self: ScenePainter)
---@field setColor fun(self: ScenePainter, r: number, g: number, b: number, a?: number)
---@field setLineWidth fun(self: ScenePainter, width: number)
---@field circle fun(self: ScenePainter, mode: "line"|"fill", x: number, y: number, radius: number)
---@field rectangle fun(self: ScenePainter, mode: "line"|"fill", x: number, y: number, width: number, height: number)
---@field line fun(self: ScenePainter, x: number, y: number, endX: number, endY: number)
---@field rotate fun(self: ScenePainter, radians: number)
---@field translate fun(self: ScenePainter, x: number, y: number)
---@field scale fun(self: ScenePainter, x: number, y?: number)

---@class ScenePaintArt
---@field draw fun(self: ScenePaintArt) draw through the current LÖVE transform and shader

---@class ScenePaintStyle
---@field rotation? number Billboard rotation in radians
---@field facing? "camera"|"upright"|"ground"
---@field scale? number positive uniform scale
---@field opacity? number from zero to one

---@class SceneDirectionalRow
---@field elevation number viewing elevation in radians from -pi/2 to pi/2
---@field directions number horizontal frames starting in column one
---@field rotate? boolean rotate a single camera-facing view with projected heading

---@class SceneDirectionalLayout
---@field directions? number equally spaced directions in a single-row atlas
---@field rows? SceneDirectionalRow[] atlas rows in increasing order of elevation
---@field columns? number atlas columns, defaults to the largest direction count

---@class SceneDirectionalAsset

---@class SceneMeshVertex
---@field position ScenePoint local coordinates relative to the authored pivot
---@field normal ScenePoint local surface normal
---@field u number
---@field v number

---@class SceneModelBounds
---@field min ScenePoint lowest indexed vertex coordinates in model space
---@field max ScenePoint highest indexed vertex coordinates in model space

---@class SceneModelBox
---@field center ScenePoint world-space center
---@field size ScenePoint full dimensions before rotation
---@field scale? ScenePoint optional positive multiplier on the target dimensions
---@field pitch? number
---@field yaw? number
---@field roll? number

---@class SceneRampMaterial
---@field ramp Image two-dimensional color lookup, X is diffuse and Y is facing
---@field lightDirection ScenePoint|"camera" world direction toward the light, or follow the active view

---@class SceneStaticModel
---@field bounds fun(self: SceneStaticModel): SceneModelBounds
---@field fitBox fun(self: SceneStaticModel, box: SceneModelBox): SceneMeshPose
---@field draw fun(self: SceneStaticModel, frame: SceneFrame, pose: SceneMeshPose, material?: SceneRampMaterial)
---@field release fun(self: SceneStaticModel)

---@class SceneAnimatedModel
---@field clipNames fun(self: SceneAnimatedModel): string[] names in imported clip order
---@field clipDuration fun(self: SceneAnimatedModel, name: string): number? seconds, or nil for an unknown clip
---@field instance fun(self: SceneAnimatedModel): SceneModelPlayer
---@field release fun(self: SceneAnimatedModel)

---@class SceneModelPlayer
---@field transitionTo fun(self: SceneModelPlayer, clip: string, seconds: number, loop?: boolean)
---@field markerCrossings fun(self: SceneModelPlayer, clip: string, seconds: number): number whole crossings during the latest update
---@field playbackState fun(self: SceneModelPlayer): string idle, playing, paused or finished
---@field play fun(self: SceneModelPlayer, clip: string, loop?: boolean)
---@field pause fun(self: SceneModelPlayer)
---@field resume fun(self: SceneModelPlayer)
---@field seek fun(self: SceneModelPlayer, seconds: number)
---@field update fun(self: SceneModelPlayer, dt: number)
---@field draw fun(self: SceneModelPlayer, frame: SceneFrame, pose: SceneMeshPose)

---@class SceneMeshAsset
---@field release fun(self: SceneMeshAsset) release the mesh after its final draw

---@class SceneFoliageSpec
---@field shape Image|Canvas alpha mask
---@field ramp Image|Canvas horizontal lighting gradient
---@field facing? "fixed"|"leaf"|"object"
---@field fill? Image|Canvas
---@field fillAmount? number
---@field fillScale? number
---@field alphaCutoff? number
---@field cardSize? number
---@field normalOffset? number
---@field lightDirection? ScenePoint
---@field windDirection? ScenePoint
---@field windStrength? number
---@field windSpeed? number
---@field rimColor? number[] RGBA, alpha controls rim strength
---@field rimPower? number
---@field rimStart? number
---@field flipV? boolean bottom-origin source UVs

---@class SceneFoliageMaterial

---@class SceneMeshPose
---@field position ScenePoint world position of the authored pivot
---@field pitch? number
---@field yaw? number
---@field roll? number
---@field scale? ScenePoint positive scale on the local axes

---@class SceneLineStyle
---@field width number Full ribbon width in world units.
---@field color? number[] RGB tint in [0,1].
---@field image? Image Cutout texture, stretched once between the endpoints.

---@class SceneBillboardPlacement
---@field position ScenePoint feet in world space
---@field height number positive world height
---@field yaw? number Fixed heading in radians around world Y. Omit to face the camera.

---@class SceneBillboardSway
---@field x number maximum X tip displacement per unit of height
---@field z number maximum Z tip displacement per unit of height
---@field phase number wave phase in radians
---@field waveX number phase advance per world X unit
---@field waveZ number phase advance per world Z unit

---@class SceneBillboardBatch
---@field release fun(self: SceneBillboardBatch)

---@class SceneLineBatch
---@field clear fun(self: SceneLineBatch)
---@field add fun(self: SceneLineBatch, from: ScenePoint, to: ScenePoint)
---@field release fun(self: SceneLineBatch)

---@class SceneWaterSize
---@field x number full width
---@field z number full depth

---@class SceneWaterWind
---@field x number world velocity along X
---@field z number world velocity along Z

---@class SceneWaterShore
---@field rise number Total height the water climbs up the shore and falls back, in world units, from 0 to 1.
---@field period? number Seconds per wash. Defaults to 5.
---@field foam? number Water thickness along the view over which foam builds up toward flat ground, in world units. Steep faces use 3.5 times as much. Defaults to 0.12.
---@field clarity? number Water thickness along the view at which the water reaches its deep color and becomes opaque, in world units. Defaults to 0.6.
---@field waves? SceneWaterWaves Raise swells that travel downwind and move the waterline along the shore.

---@class SceneWaterWaves
---@field height number Height from trough to crest in world units at full wind strength. The wind passed to `update` scales it and sets the direction.
---@field length? number Distance between crests of the longest swell in world units. Defaults to 4.
---@field period? number Seconds between crests of the longest swell passing a point. Defaults to 3.

---@class SceneWaterSpec
---@field center ScenePoint center of the water plane
---@field size SceneWaterSize
---@field terrain? SceneHeightfield
---@field shore? SceneWaterShore Draw stylized waves and foam, and wash the water up and down the shore around its resting level.
---@field shape? "ellipse"
---@field reflection? Image|Canvas alpha silhouette panorama

---@class SceneWakeEmitter
---@field move fun(self: SceneWakeEmitter, x: number, feetY: number, z: number, dt: number)

---@class SceneWaterImpulse
---@field strength number signed displacement

---@class SceneWaterSurface
---@field depthAt fun(self: SceneWaterSurface, x: number, z: number): number
---@field level fun(self: SceneWaterSurface, x?: number, z?: number): number Current height of the surface; with a point, including the waves there.
---@field disturb fun(self: SceneWaterSurface, x: number, z: number, options: SceneWaterImpulse): boolean
---@field wakeEmitter fun(self: SceneWaterSurface): SceneWakeEmitter
---@field update fun(self: SceneWaterSurface, dt: number, wind?: SceneWaterWind)
---@field texture fun(self: SceneWaterSurface, eye: ScenePoint, daylight?: number): Canvas
---@field setReflection fun(self: SceneWaterSurface, panorama?: Image|Canvas)
---@field setShore fun(self: SceneWaterSurface, settings: SceneWaterShore) Change the shore settings of water created with them; leave out `waves` to return to a flat surface.
---@field getShore fun(self: SceneWaterSurface): SceneWaterShore? A copy of the shore settings with their defaults filled in, or nil for water without a shore.
---@field setTerrain fun(self: SceneWaterSurface, field?: SceneHeightfield) Measure depths over another heightfield, or over flat ground one unit below the water without one.
---@field release fun(self: SceneWaterSurface)

---@class SceneFrame
---@field water fun(self: SceneFrame, surface: SceneWaterSurface, daylight?: number)
---@field background fun(self: SceneFrame, draw: fun()) draw far-plane geometry in uncovered pixels before translucent paint
---@field lineBatch fun(self: SceneFrame, batch: SceneLineBatch)
---@field billboardBatch fun(self: SceneFrame, batch: SceneBillboardBatch, maxDepth?: number, sway?: SceneBillboardSway)
---@field line3D fun(self: SceneFrame, from: ScenePoint, to: ScenePoint, style: SceneLineStyle)
---@field foliage fun(self: SceneFrame, asset: SceneMeshAsset, pose: SceneMeshPose, material: SceneFoliageMaterial, seconds?: number)
---@field mesh fun(self: SceneFrame, asset: SceneMeshAsset, pose: SceneMeshPose, material?: SceneRampMaterial)
---@field directional fun(self: SceneFrame, asset: SceneDirectionalAsset, pose: SceneStackPose, style: SceneBillboardStyle)
---@field billboardAt fun(self: SceneFrame, position: ScenePoint, style: ScenePaintStyle, art: ScenePaintArt|fun(p: ScenePainter))
---@field stack fun(self: SceneFrame, asset: SceneStackAsset, pose: SceneStackPose, size: SceneStackSize)
---@field billboard fun(self: SceneFrame, image: Image, position: ScenePoint, style: SceneBillboardStyle)

---@class SceneHeightGrid
---@field originX number
---@field originZ number
---@field spacingX number
---@field spacingZ number
---@field cellsX number
---@field cellsZ number

---@class SceneTerrace
---@field step number world height between shelves
---@field hardness number 0 keeps the painted slope; 1 makes flat shelves joined by vertical walls; between, shelves joined by ramps
---@field base? number height of the lowest shelf; heights below it stay as painted (default low)
---@field hardnessMap? string|ImageData|SceneHeightRaster grayscale image the size of the height image giving each grid corner's hardness: black keeps the painted slope, the terrace's hardness makes its ramps and white makes vertical walls
---@field detail? number collision samples per pixel along each axis, a whole number from 1 to 16 (default 4)

---@class SceneHeightmapSettings
---@field low number world height of black
---@field high number world height of white
---@field spacing? number world distance between neighboring pixels (default 1)
---@field originX? number world X of the top-left pixel (default centers the map)
---@field originZ? number world Z of the top-left pixel (default centers the map)
---@field terrace? SceneTerrace

---@class SceneGroundSpeckle
---@field color number[] RGB in [0, 1] for the chosen facets
---@field share number fraction of the band's gentle facets, from 0 to 1

---@class SceneGroundBand
---@field top? number world height where the band ends; only the last band may leave it out
---@field color number[] RGB in [0, 1] of gentle facets
---@field cliff? number[] RGB in [0, 1] of facets steeper than cliffAngle (default: no cliff color)
---@field speckle? SceneGroundSpeckle

---@class SceneGroundStyle
---@field bands SceneGroundBand[] height bands from lowest to highest, chosen by each facet's center
---@field cliffAngle? number slope in radians above which a band uses its cliff color (default pi/4)
---@field paint? string|ImageData image stretched over the map; opaque pixels color the gentle ground under them
---@field paintEdges? "pixel"|"facet" "pixel" (default) draws the paint pixel by pixel in a layer over the ground; "facet" colors each facet with the pixel under its center

---@class SceneHeightRaster
---@field width number
---@field height number
---@field maxValue number
---@field get fun(self: SceneHeightRaster, column: number, row: number): number

---@class SceneHeightfield
---@field grid fun(self: SceneHeightfield): SceneHeightGrid a copy of the origin, spacing and cell counts
---@field surface fun(self: SceneHeightfield, x: number, z: number): number, number, number
---@field corners fun(self: SceneHeightfield, i: number, j: number): number, number, number, number
---@field footprintRange fun(self: SceneHeightfield, x0: number, z0: number, x1: number, z1: number): number?, number?
---@field rayDepth fun(self: SceneHeightfield, x: number, y: number, z: number, dx: number, dy: number, dz: number): number

---@class SceneCapsule
---@field feet ScenePoint bottom of the upright capsule in world units
---@field radius number
---@field height number full height including both rounded ends

---@class SceneCharacterSpec
---@field feet ScenePoint
---@field radius number
---@field height number
---@field stepHeight? number
---@field maxDrop? number
---@field maxSlopeAngle? number
---@field owner? any
---@field layer? string
---@field sensor? boolean

---@class SceneCharacter
---@field shape fun(self: SceneCharacter): SceneCapsule
---@field move fun(self: SceneCharacter, delta: ScenePoint, grounded?: boolean, filter?: SceneQueryFilter): SceneCapsuleMotion
---@field support fun(self: SceneCharacter, maxDrop: number, filter?: SceneQueryFilter): SceneCapsuleSupport?
---@field tryHeight fun(self: SceneCharacter, height: number, filter?: SceneQueryFilter): boolean
---@field place fun(self: SceneCharacter, feet: ScenePoint, filter?: SceneQueryFilter): boolean Move the capsule's feet to a point without sweeping, unless it would overlap a solid there.

---@class SceneCapsuleContact
---@field instance SceneInstance
---@field sensor boolean true for a sensor contact
---@field owner? any game identity supplied at placement
---@field layer string collision layer name
---@field fraction number time of first blocking contact in [0,1]
---@field normal ScenePoint outward unit normal
---@field penetration number minimum separation distance for an embedded start

---@class SceneCapsuleSupport
---@field instance SceneInstance
---@field sensor boolean
---@field owner? any
---@field layer string
---@field gap number downward travel of the feet to first support
---@field point ScenePoint world-space surface contact
---@field normal ScenePoint outward unit normal

---@class SceneGroundFollow
---@field maxDrop number maximum downward correction after movement
---@field stepHeight? number maximum rise for a grounded horizontal move, defaults to zero
---@field maxSlopeAngle? number maximum walkable slope in radians, defaults to pi/4

---@class SceneCapsuleMotion
---@field support? SceneCapsuleSupport support selected by ground following
---@field stepped boolean traversed a raised step
---@field feet ScenePoint final feet in world coordinates
---@field displacement ScenePoint actual travel including initial separation
---@field contacts SceneCapsuleContact[] contacts in resolution order
---@field exhausted boolean contact budget ended with unresolved motion or penetration

---@class SceneCollisionPlacement
---@field sensor? boolean query as a nonblocking sensor, defaults to false
---@field visible? boolean draw this placement, defaults to true
---@field collision? boolean include this placement in spatial queries, defaults to true
---@field layer? string collision layer name, defaults to "default"
---@field owner? any opaque game identity shared by related placements

---@class SceneQueryFilter Optional restrictions for a spatial query.
---@field sensors? "include"|"only"|"exclude" defaults to exclude for all spatial queries
---@field mask? table<string, boolean> include layers mapped to true
---@field ignoreOwner? any skip every placement with this owner
---@field ignore? SceneInstance live instance in this world to skip

---@class SceneSphereMonitor
---@field update fun(self: SceneSphereMonitor, center: ScenePoint): SceneInstance[], SceneInstance[]

---@class SceneDaylightMaterial
---@field ramp? Image painted diffuse gradient
---@field bias? number offset along the diffuse ramp
---@field foliage? SceneFoliageMaterial camera-facing cutout renderer
---@field grass? boolean weight wind by the mesh vertical UV
---@field windStrength? number
---@field windSpeed? number
---@field alphaCutoff? number
---@field rim? number[] enable, size, light alignment, softness
---@field rimColor? number[] RGB
---@field specular? number[] enable, size, softness
---@field specularColor? number[] RGB
---@field castShadow? boolean defaults to true for opaque parts and foliage

---@class SceneModelPart
---@field mesh SceneMeshAsset
---@field material? SceneDaylightMaterial

---@class SceneModelAsset
---@field parts SceneModelPart[]

---@alias SceneParticleValue number|{min:number,max:number}

---@class SceneParticleLayer
---@field rotation? SceneParticleValue Billboard angle in radians
---@field shape? "ring"|"disk"|"cone"
---@field angle? number Cone half-angle in radians
---@field length? number Maximum spawn distance along a cone ray
---@field velocityLimit? {speed:number,decay:number,sizeDrag?:number}
---@field collisionPlane? {normal:ScenePoint,point?:ScenePoint,bounce?:number}
---@field sizeOverLife? number[][] Normalized age and size multiplier keys
---@field opacityOverLife? number[][] Billboard age and opacity keys
---@field art? ScenePaintArt Camera-facing artwork, alternative to asset
---@field asset? SceneModelAsset|SceneStaticModel
---@field count number
---@field lifetime SceneParticleValue Seconds
---@field size SceneParticleValue Starting uniform mesh scale
---@field radius? SceneParticleValue Initial spread radius in the contact plane
---@field peakSize? number Optional scale at one quarter of the lifetime
---@field endSize? number Defaults to zero
---@field speed? SceneParticleValue Launch speed along the cone ray or radially along the contact surface
---@field acceleration? ScenePoint Constant world-space acceleration in units per second squared
---@field drag? number Exponential velocity damping per second, default zero
---@field lift? SceneParticleValue Speed along the contact normal
---@field offset? SceneParticleValue Initial offset along the contact normal

---@class SceneParticleFieldOptions
---@field position ScenePoint Center in world space
---@field extent? ScenePoint Spawn box half extents
---@field count number Number of looping billboards
---@field lifetime number Seconds per cycle
---@field size number Initial diameter
---@field endSize? number Final diameter
---@field velocity? ScenePoint Initial world velocity
---@field acceleration? ScenePoint Constant world acceleration
---@field angularVelocity? number Radians per second
---@field color? number[] Initial RGBA
---@field endColor? number[] Final RGBA
---@field seed? number Integer placement seed
---@field blendMode? "alpha"|"add" Defaults to alpha
---@field texture? Image Shared billboard texture

---@class SceneParticleField
---@field setPosition fun(self: SceneParticleField, position: ScenePoint)
---@field release fun(self: SceneParticleField)

---@class SceneEmitterOptions
---@field position ScenePoint
---@field rate number Emissions per second
---@field normal? ScenePoint Defaults to +Y
---@field extent? ScenePoint Axis-aligned spawn box half extents

---@class SceneParticleEmitter
---@field stop fun(self: SceneParticleEmitter)
---@field setPosition fun(self: SceneParticleEmitter, position: ScenePoint)

---@class SceneWorldOptions
---@field particleLimit? number Shared capacity for live particles and reserved field slots. Defaults to 256.
---@field lighting? "daylight"
---@field shadowResolution? number Directional shadow map width and height in pixels. Defaults to 1024.
---@field msaa? number Samples requested for the internal solid scene canvas. Defaults to 0.

---@class ScenePointLight
---@field position ScenePoint
---@field color number[] Linear RGB intensity multipliers
---@field range number Positive world-space radius
---@field intensity? number Defaults to 1

---@class SceneShadowSettings
---@field enabled? boolean Draw and sample the shadow map. Defaults to true.
---@field resolution? number Shadow map width and height in pixels. Defaults to the world's shadowResolution.
---@field filter? "soft"|"hard" Blend four depth comparisons, or use one for hard texel edges. Defaults to soft.

---@class SceneDirectionalLight
---@field setDirection fun(self: SceneDirectionalLight, rays: ScenePoint)
---@field setColor fun(self: SceneDirectionalLight, rgb: number[], intensity?: number)
---@field setShadows fun(self: SceneDirectionalLight, settings: SceneShadowSettings) Change only the supplied shadow settings.
---@field getShadows fun(self: SceneDirectionalLight): SceneShadowSettings Current settings with every field present.
---@field shadowUpdates number

---@class SceneModelInstance
---@field setTransform fun(self: SceneModelInstance, pose: SceneMeshPose) Replace the instance pose.
---@field setPosition fun(self: SceneModelInstance, position: ScenePoint)
---@field setCastShadow fun(self: SceneModelInstance, enabled: boolean) Let this placement cast sun shadows; parts with castShadow = false stay off.

---@class SceneWorld
---@field emit fun(self: SceneWorld, effect: SceneParticleLayer[], position: ScenePoint, normal: ScenePoint): number
---@field addParticleField fun(self: SceneWorld, spec: SceneParticleFieldOptions): SceneParticleField
---@field startEmitter fun(self: SceneWorld, effect: SceneParticleLayer[], options: SceneEmitterOptions): SceneParticleEmitter
---@field updateParticles fun(self: SceneWorld, dt: number)
---@field sun SceneDirectionalLight
---@field setPointLights fun(self: SceneWorld, lights: ScenePointLight[]) Replace up to four local lights for retained mesh models.
---@field addModel fun(self: SceneWorld, asset: SceneModelAsset|SceneStaticModel, pose: SceneMeshPose, overrides?: SceneDaylightMaterial[]): SceneModelInstance
---@field remove fun(self: SceneWorld, instance: SceneInstance|SceneModelInstance)
---@field release fun(self: SceneWorld)
---@field supportCapsule fun(self: SceneWorld, shape: SceneCapsule, maxDrop: number, maxSlopeAngle?: number, filter?: SceneQueryFilter): SceneCapsuleSupport?
---@field canResizeCapsule fun(self: SceneWorld, shape: SceneCapsule, height: number, filter?: SceneQueryFilter): boolean
---@field moveCapsule fun(self: SceneWorld, shape: SceneCapsule, delta: ScenePoint, filter?: SceneQueryFilter, groundFollow?: SceneGroundFollow): SceneCapsuleMotion
---@field overlapCapsule fun(self: SceneWorld, shape: SceneCapsule, filter?: SceneQueryFilter): SceneCapsuleContact?
---@field sweepSphere fun(self: SceneWorld, center: ScenePoint, radius: number, delta: ScenePoint, filter?: SceneQueryFilter): SceneCapsuleContact?
---@field overlapSphere fun(self: SceneWorld, center: ScenePoint, radius: number, filter?: SceneQueryFilter): SceneCapsuleContact[]
---@field monitorSphere fun(self: SceneWorld, radius: number, filter?: SceneQueryFilter): SceneSphereMonitor
---@field routeCapsule fun(self: SceneWorld, shape: SceneCapsule, points: ScenePoint[], links: number[][], startId: number, goalId: number, filter?: SceneQueryFilter): number[]?
---@field sweepCapsule fun(self: SceneWorld, shape: SceneCapsule, delta: ScenePoint, filter?: SceneQueryFilter): SceneCapsuleContact?
---@field addCharacter fun(self: SceneWorld, spec: SceneCharacterSpec): SceneCharacter
---@field addTerrain fun(self: SceneWorld, field: SceneHeightfield, material?: SceneMaterial, collision?: SceneCollisionPlacement): SceneInstance
---@field addBox fun(self: SceneWorld, spec: SceneSolidPlacement): ScenePrimitiveInstance
---@field addPlane fun(self: SceneWorld, spec: ScenePlanePlacement): ScenePrimitiveInstance
---@field addRamp fun(self: SceneWorld, spec: SceneSolidPlacement): ScenePrimitiveInstance
---@field raycast fun(self: SceneWorld, ray: SceneRay, maxDistance: SceneRayDistance, filter?: SceneQueryFilter): SceneHit?
---@field draw fun(self: SceneWorld, camera: SceneCamera, mode?: "wireframe"|"solid", submit?: fun(frame: SceneFrame), target?: Canvas, depthTarget?: Canvas): number?

local painter = require("tuascene3d_paint")

---@param paint fun(p: ScenePainter)
---@return ScenePaintArt
local function billboardArt(paint)
  return painter.create(paint)
end

local sweepRamp = require("tuascene3d_ramp_sweep")
local capsuleQueries = require("tuascene3d_capsule")
local sweepBox = capsuleQueries.box
local terrain = require("tuascene3d_heightfield")

---@alias SceneHeightSampler fun(worldX: number, worldZ: number): number

---@param grid SceneHeightGrid
---@param heights number[]|SceneHeightSampler
---@return SceneHeightfield
local function heightfield(grid, heights)
  return terrain.create(grid, heights)
end

---@param image string|ImageData|SceneHeightRaster grayscale PNG path, image data or decoded PGM
---@param settings SceneHeightmapSettings
---@return SceneHeightfield
local function heightmap(image, settings)
  return terrain.fromImage(image, settings)
end

local axes = { "x", "y", "z" }

local function finite(n)
  return type(n) == "number" and n > -math.huge and n < math.huge
end

local function point(x, y, z)
  return { x = x, y = y, z = z }
end

local function isRecord(v)
  local kind = type(v)
  return kind == "table" or kind == "userdata" or kind == "cdata"
end

local function checkPoint(v, message)
  assert(
    isRecord(v) and finite(v.x) and finite(v.y) and finite(v.z),
    message or "expected finite x, y, z"
  )
  return v
end

local function offset(a, b, t)
  return point(a.x + b.x * t, a.y + b.y * t, a.z + b.z * t)
end

local function dot(a, b)
  return a.x * b.x + a.y * b.y + a.z * b.z
end

local function unit(v, message)
  -- Scale before squaring so even very large and very small directions retain their length ratio.
  local scale = math.max(math.abs(v.x * 1.0), math.abs(v.y * 1.0), math.abs(v.z * 1.0))
  assert(scale > 0 and finite(scale), message or "expected a nonzero finite direction")
  local x, y, z = v.x / scale, v.y / scale, v.z / scale
  local length = math.sqrt(x * x + y * y + z * z)
  return point(x / length, y / length, z / length)
end

local function cross(a, b)
  return point(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
end

local Camera = {}
Camera.__index = Camera

local function perspectiveHalfHeight(radians)
  assert(
    finite(radians) and radians > 0 and radians < math.pi,
    "vertical field of view must be between zero and pi radians"
  )
  return math.tan(radians / 2)
end

local function fogStop(color, intensity)
  assert(type(color) == "table", "fog stop needs RGBA")
  for i = 1, 4 do
    assert(finite(color[i]) and color[i] >= 0 and color[i] <= 1, "fog RGBA must be in [0,1]")
  end
  return { color[1], color[2], color[3], color[4] * intensity }
end

function Camera:setFog(profile)
  if profile == nil then
    self.fog = nil
    return
  end
  local first, last = profile.startDepth, profile.endDepth
  assert(finite(first) and finite(last) and first >= 0 and last > first, "invalid fog depth range")
  local middle = profile.middleDepth
  if middle == nil then middle = first + (last - first) / 2 end
  assert(finite(middle) and first < middle and middle < last, "invalid middle fog depth")
  local intensity = profile.intensity
  if intensity == nil then intensity = 1 end
  assert(finite(intensity) and intensity >= 0 and intensity <= 1, "fog intensity must be in [0,1]")
  local mode = profile.distanceMode or "forward"
  assert(mode == "forward" or mode == "ground", "invalid fog distance mode")
  local visibility = profile.visibilityRange
  assert(visibility == nil or finite(visibility) and visibility > 0, "invalid fog visibility range")
  local density, falloff = profile.density, profile.heightFalloff or 0
  assert(density == nil or finite(density) and density >= 0, "invalid fog density")
  assert(finite(falloff) and falloff >= 0, "invalid fog height falloff")
  self.fog = {
    extinction = { density or -1, falloff },
    ground = mode == "ground",
    inverseVisibility = visibility and 1 / visibility or 0,
    range = { first, 1 / (middle - first), middle, 1 / (last - middle) },
    near = fogStop(profile.near, intensity),
    middle = fogStop(profile.middle, intensity),
    far = fogStop(profile.far, intensity),
  }
end

local function lensChanged(camera)
  if not (camera.lensHeight or camera.tiltShift or camera.depthOfField) and camera.lensCanvases then
    require("tuascene3d_lens").release(camera)
  end
end

function Camera:setResolution(height)
  self.lensHeight = height ~= nil and require("tuascene3d_lens").height(height) or nil
  lensChanged(self)
end

function Camera:setTiltShift(settings)
  self.tiltShift = settings ~= nil and require("tuascene3d_lens").tiltShift(settings) or nil
  lensChanged(self)
end

function Camera:setDepthOfField(settings)
  self.depthOfField = settings ~= nil and require("tuascene3d_lens").depthOfField(settings) or nil
  lensChanged(self)
end

function Camera:setFovY(radians)
  assert(self.perspective, "setFovY needs a perspective camera")
  self.halfHeight = perspectiveHalfHeight(radians)
  self.planes = nil
end

local atan2 = math.atan2 or math.atan

-- The view is right-handed, as in glTF and OpenGL: a new camera looks toward
-- -Z with +Y up and +X on its right. Seen from above with north (-Z) at the
-- top, +X is right and +Z is down, the way an image or an LDtk map lays out
-- its columns and rows. A camera looking straight down keeps north at the top.
function Camera:lookAt(eye, target)
  local forward = unit(offset(checkPoint(target), checkPoint(eye), -1))
  local up = math.abs(forward.y) > 0.9999 and point(0, 0, -1) or point(0, 1, 0)
  self.eye = point(eye.x, eye.y, eye.z)
  self.forward = forward
  self.viewElevation = math.asin(math.max(-1, math.min(1, -forward.y)))
  self.viewAzimuth = (forward.x == 0 and forward.z == 0) and 0 or atan2(-forward.x, -forward.z)
  self.right = unit(cross(forward, up))
  self.up = cross(self.right, forward)
  local horizontal = point(-forward.z, 0, forward.x)
  self.uprightRight = dot(horizontal, horizontal) > 1e-10 and unit(horizontal) or self.right
end

function Camera:setViewport(x, y, width, height)
  assert(
    finite(x) and finite(y) and finite(width) and width > 0 and finite(height) and height > 0,
    "viewport needs a finite origin and positive dimensions"
  )
  self.x, self.y, self.width, self.height = x, y, width, height
  self.planes = nil
end

function Camera:setProjectionOffset(x, y)
  assert(finite(x) and finite(y), "projection offset needs finite logical pixels")
  self.offsetX, self.offsetY = x, y
  self.planes = nil
end

-- Camera-space side planes include projection offsets (split and asymmetric views).
local function sphereDepth(camera, x, y, z, radius, maxDepth)
  local planes = camera.planes
  if not planes then
    local unitPerPixel = 2 * camera.halfHeight / camera.height
    planes = {
      (camera.width / 2 + camera.offsetX) * unitPerPixel,
      (camera.width / 2 - camera.offsetX) * unitPerPixel,
      (camera.height / 2 - camera.offsetY) * unitPerPixel,
      (camera.height / 2 + camera.offsetY) * unitPerPixel,
    }
    for i = 1, 4 do
      planes[i + 4] = camera.perspective and math.sqrt(1 + planes[i] ^ 2) or 1
    end
    camera.planes = planes
  end
  x, y, z = x - camera.eye.x, y - camera.eye.y, z - camera.eye.z
  local f, r, u = camera.forward, camera.right, camera.up
  local depth = x * f.x + y * f.y + z * f.z
  if depth + radius < camera.near or (maxDepth and depth - radius > maxDepth) then
    return nil
  end
  local scale = camera.perspective and depth or 1
  local horizontal = x * r.x + y * r.y + z * r.z
  local vertical = x * u.x + y * u.y + z * u.z
  if
    horizontal < -planes[1] * scale - radius * planes[5]
    or horizontal > planes[2] * scale + radius * planes[6]
    or vertical < -planes[3] * scale - radius * planes[7]
    or vertical > planes[4] * scale + radius * planes[8]
  then
    return nil
  end
  return depth
end

local function checkMaxDepth(maxDepth)
  assert(maxDepth == nil or (finite(maxDepth) and maxDepth >= 0), "maxDepth must be nonnegative")
end

function Camera:sphereVisible(center, radius, maxDepth)
  checkMaxDepth(maxDepth)
  checkPoint(center)
  assert(finite(radius) and radius >= 0, "sphere radius must be nonnegative")
  return sphereDepth(self, center.x, center.y, center.z, radius, maxDepth) ~= nil
end

local function screenPosition(camera, relative, depth)
  local scale = camera.height / (2 * camera.halfHeight)
  if camera.perspective then
    scale = scale / depth
  end
  return camera.x + camera.width / 2 + camera.offsetX + dot(relative, camera.right) * scale,
    camera.y + camera.height / 2 + camera.offsetY - dot(relative, camera.up) * scale
end

function Camera:project(position)
  local relative = offset(checkPoint(position), self.eye, -1)
  local depth = dot(relative, self.forward)
  if self.perspective and depth <= 0 then
    return { depth = depth, visible = false }
  end
  local x, y = screenPosition(self, relative, depth)
  return {
    x = x,
    y = y,
    depth = depth,
    visible = depth >= self.near
      and x >= self.x
      and x < self.x + self.width
      and y >= self.y
      and y < self.y + self.height,
  }
end

function Camera:screenRay(x, y)
  assert(finite(x) and finite(y), "expected finite screen coordinates")
  local scale = 2 * self.halfHeight / self.height
  local dx = (x - self.x - self.width / 2 - self.offsetX) * scale
  local dy = (self.y + self.height / 2 + self.offsetY - y) * scale
  if self.perspective then
    local direction = unit(offset(offset(self.forward, self.right, dx), self.up, dy))
    return { origin = point(self.eye.x, self.eye.y, self.eye.z), direction = direction }
  end
  local origin = offset(offset(self.eye, self.right, dx), self.up, dy)
  return { origin = origin, direction = point(self.forward.x, self.forward.y, self.forward.z) }
end

local World = {}
World.__index = World

local function angleComponents(angle, field)
  if angle == nil then
    return 1, 0
  end
  assert(finite(angle), field .. " must be finite radians")
  -- Preserve shared seams at cardinal rotations.
  local turn = angle % (2 * math.pi)
  if turn == 0 then
    return 1, 0
  end
  if turn == math.pi / 2 then
    return 0, 1
  end
  if turn == math.pi then
    return -1, 0
  end
  if turn == 3 * math.pi / 2 then
    return 0, -1
  end
  return math.cos(angle), math.sin(angle)
end

local function placementBasis(spec, name)
  local cr, sr = angleComponents(spec.roll, name .. ".roll")
  local cp, sp = angleComponents(spec.pitch, name .. ".pitch")
  local cy, sy = angleComponents(spec.yaw, name .. ".yaw")
  if cr == 1 and cp == 1 and cy == 1 and sr == 0 and sp == 0 and sy == 0 then
    return
  end
  -- Columns of Ry * Rx * Rz: the local axes in world space.
  return {
    x = point(cy * cr + sy * sp * sr, cp * sr, -sy * cr + cy * sp * sr),
    y = point(-cy * sr + sy * sp * cr, cp * cr, sy * sr + cy * sp * cr),
    z = point(sy * cp, -sp, cy * cp),
  }
end

local function rotate(basis, v)
  return point(
    basis.x.x * v.x + basis.y.x * v.y + basis.z.x * v.z,
    basis.x.y * v.x + basis.y.y * v.y + basis.z.y * v.z,
    basis.x.z * v.x + basis.y.z * v.y + basis.z.z * v.z
  )
end

local function unrotate(basis, v)
  return point(dot(basis.x, v), dot(basis.y, v), dot(basis.z, v))
end

local white = { 1, 1, 1 }
local defaultMaterial = {}
local function applyMaterial(item, material, name, colorOverride)
  if material == nil then
    material = defaultMaterial
  end
  assert(isRecord(material), name .. ".material needs a material record")
  local width, levels = material.outlineWidth, material.ditherLevels
  if width == nil then
    width = 0
  end
  assert(finite(width) and width >= 0, "material.outlineWidth must be finite and nonnegative")
  if levels ~= nil then
    assert(
      finite(levels) and levels >= 2 and levels <= 256 and levels % 1 == 0,
      "material.ditherLevels must be an integer from 2 to 256"
    )
  end
  item.outlineWidth, item.ditherLevels = width, levels or 0
  local color = colorOverride or material.color or white
  assert(isRecord(color), name .. ".color needs three RGB channels in [0, 1]")
  for i = 1, 3 do
    assert(
      finite(color[i]) and color[i] >= 0 and color[i] <= 1,
      name .. ".color needs RGB in [0, 1]"
    )
  end
  item.color = { color[1], color[2], color[3] }
end

local function scaledSize(spec, size, name)
  if spec.scale ~= nil then
    local k = checkPoint(spec.scale, name .. ".scale needs finite x, y, z")
    assert(k.x > 0 and k.y > 0 and k.z > 0, name .. ".scale must be positive on every axis")
    size = point(size.x * k.x, size.y * k.y, size.z * k.z)
  end
  return size
end

local function fitModelBox(lo, hi, box)
  assert(isRecord(box), "fitBox expects a record with center and size")
  local center = checkPoint(box.center, "fitBox.center needs finite x, y, z")
  local size = scaledSize(box, checkPoint(box.size, "fitBox.size needs finite x, y, z"), "fitBox")
  local scale, pivot = {}, {}
  for _, axis in ipairs({ "x", "y", "z" }) do
    local span = hi[axis] - lo[axis]
    local target = size[axis]
    if span == 0 then
      assert(target == 0, "fitBox needs zero size on a flat model axis: " .. axis)
      scale[axis] = 1
    else
      assert(target > 0, "fitBox needs positive size on model axis: " .. axis)
      scale[axis] = target / span
    end
    assert(finite(scale[axis]) and scale[axis] > 0, "fitBox scale outside numeric range")
    pivot[axis] = (lo[axis] * 0.5 + hi[axis] * 0.5) * scale[axis]
  end
  local basis = placementBasis(box, "fitBox")
  if basis then
    pivot = rotate(basis, pivot)
  end
  return {
    position = checkPoint(offset(center, pivot, -1)),
    scale = scale,
    yaw = box.yaw,
    pitch = box.pitch,
    roll = box.roll,
  }
end

local function buildSolid(spec, ramp)
  local name = ramp and "addRamp" or "addBox"
  assert(isRecord(spec), name .. " expects a record with center and size")
  local c = checkPoint(spec.center, name .. ".center needs finite x, y, z at the bounds center")
  local size =
    checkPoint(spec.size, name .. ".size needs finite x, y, z giving the full dimensions")
  size = scaledSize(spec, size, name)
  assert(size.x > 0 and size.y > 0 and size.z > 0, name .. ".size must be positive on every axis")
  local box = { lo = offset(c, size, -0.5), hi = offset(c, size, 0.5) }
  box.center = point(c.x, c.y, c.z)
  box.basis = placementBasis(spec, name)
  if ramp then
    box.rampHalf = point(size.x / 2, size.y / 2, size.z / 2)
    box.slopeNormal = unit(point(-size.y, size.x, 0))
  end
  applyMaterial(box, spec.material, name, spec.color)
  checkPoint(box.lo)
  checkPoint(box.hi)
  -- Binary corner index: bit 0 selects high X, bit 1 high Y, bit 2 high Z.
  box.corners = {}
  for i = 0, 7 do
    local corner = point(
      i % 2 == 1 and box.hi.x or box.lo.x,
      math.floor(i / 2) % 2 == 1 and box.hi.y or box.lo.y,
      i >= 4 and box.hi.z or box.lo.z
    )
    if box.basis then
      corner = offset(c, rotate(box.basis, offset(corner, c, -1)), 1)
    end
    box.corners[i + 1] = checkPoint(corner)
  end
  -- The slope and bottom meet at the low end. Clipping against a bounding
  -- box lid as well would give vertical downcasts a false horizontal face.
  if ramp then
    box.lo.x, box.hi.y = -math.huge, math.huge
  end
  return box
end

local planeFaces = { { 1, 2, 3, 4, 1 } }
local planeEdges = { { 1, 2 }, { 2, 3 }, { 3, 4 }, { 4, 1 } }

local function buildPlane(spec)
  assert(isRecord(spec), "addPlane expects a placement")
  local c = checkPoint(spec.center, "addPlane.center needs finite x, y, z")
  assert(finite(spec.width) and spec.width > 0, "addPlane.width must be finite and positive")
  assert(finite(spec.depth) and spec.depth > 0, "addPlane.depth must be finite and positive")
  local side = spec.collisionSide
  assert(
    side == nil or side == "both" or side == "front" or side == "back",
    "addPlane.collisionSide must be both, front or back"
  )
  local size = scaledSize(spec, point(spec.width, 0, spec.depth), "addPlane")
  local lo, hi = checkPoint(offset(c, size, -0.5)), checkPoint(offset(c, size, 0.5))
  local item = {
    plane = true,
    side = side == "front" and 1 or side == "back" and -1 or nil,
    center = point(c.x, c.y, c.z),
    basis = placementBasis(spec, "addPlane"),
    lo = lo,
    hi = hi,
    corners = { lo, point(lo.x, c.y, hi.z), hi, point(hi.x, c.y, lo.z) },
    faces = planeFaces,
    edges = planeEdges,
  }
  if item.basis then
    for i, corner in ipairs(item.corners) do
      item.corners[i] = checkPoint(offset(c, rotate(item.basis, offset(corner, c, -1)), 1))
    end
  end
  applyMaterial(item, spec.material, "addPlane")
  return item
end

local Primitive = {}
Primitive.__index = Primitive

local function copyPoint(v)
  return v and point(v.x, v.y, v.z)
end

local function geometry(kind, spec)
  if kind == "plane" then
    return buildPlane(spec)
  end
  return buildSolid(spec, kind == "ramp")
end

local function insert(world, item, handle, collision)
  assert(world.solids, "Scene3D world was released")
  if collision ~= nil then
    assert(isRecord(collision), "expected Scene3D collision placement options")
    local layer = collision.layer
    assert(
      layer == nil or (type(layer) == "string" and layer ~= ""),
      "expected a nonempty collision layer name"
    )
    assert(
      collision.visible == nil or type(collision.visible) == "boolean",
      "visible must be a boolean"
    )
    assert(
      collision.collision == nil or type(collision.collision) == "boolean",
      "collision must be a boolean"
    )
    assert(
      collision.sensor == nil or type(collision.sensor) == "boolean",
      "sensor must be a boolean"
    )
    item.sensor = collision.sensor
    item.layer, item.owner = layer, collision.owner
    item.collidable = collision.collision ~= false
  end
  item.layer = item.layer or "default"
  local index = #world.solids + 1
  handle.world, handle.index = world, index
  item.handle = handle
  world.solids[index] = item
  if not collision or collision.visible ~= false then
    world.visible[#world.visible + 1] = handle
    handle.drawIndex = #world.visible
    world.meshCount = nil
  end
  return handle
end

local function addPrimitive(world, spec, kind)
  local item = geometry(kind, spec)
  -- Snapshot author input. Scale changes always start from the original size.
  local handle = setmetatable({
    kind = kind,
    spec = {
      size = copyPoint(spec.size),
      collisionSide = spec.collisionSide,
      width = spec.width,
      depth = spec.depth,
      center = item.center,
      scale = copyPoint(spec.scale),
      yaw = spec.yaw,
      pitch = spec.pitch,
      roll = spec.roll,
      material = {
        color = item.color,
        outlineWidth = item.outlineWidth,
        ditherLevels = item.ditherLevels ~= 0 and item.ditherLevels or nil,
      },
    },
  }, Primitive)
  return insert(world, item, handle, spec)
end

function World:addBox(spec)
  return addPrimitive(self, spec, "box")
end
function World:addRamp(spec)
  return addPrimitive(self, spec, "ramp")
end
function World:addPlane(spec)
  return addPrimitive(self, spec, "plane")
end

function Primitive:setTransform(pose)
  local world = assert(self.world, "cannot transform a removed Scene3D instance")
  assert(isRecord(pose), "setTransform expects a placement transform")
  local spec = {}
  for key, value in pairs(self.spec) do
    spec[key] = value
  end
  for _, key in ipairs({ "center", "scale", "yaw", "pitch", "roll" }) do
    if pose[key] ~= nil then
      spec[key] = pose[key]
    end
  end
  local item = geometry(self.kind, spec)
  spec.center, spec.scale = item.center, copyPoint(spec.scale)
  local previous = world.solids[self.index]
  item.handle, item.layer, item.owner = self, previous.layer, previous.owner
  item.collidable, item.sensor = previous.collidable, previous.sensor
  world.solids[self.index], self.spec = item, spec
  if self.drawIndex then
    world.meshCount = nil
  end
end

local function checkHandle(world, handle)
  assert(
    type(handle) == "table"
      and handle.world == world
      and world.solids[handle.index]
      and world.solids[handle.index].handle == handle,
    "expected a live instance from this world"
  )
  return handle
end

local function checkFilter(world, filter)
  if filter == nil then
    return
  end
  assert(isRecord(filter), "expected a Scene3D query filter")
  local sensors = filter.sensors
  assert(
    sensors == nil or sensors == "only" or sensors == "include" or sensors == "exclude",
    "expected sensors to be exclude, include or only"
  )
  if filter.ignore ~= nil then
    checkHandle(world, filter.ignore)
  end
  if filter.mask ~= nil then
    assert(isRecord(filter.mask), "expected a layer mask mapping names to booleans")
    for layer, enabled in pairs(filter.mask) do
      assert(
        type(layer) == "string" and layer ~= "" and type(enabled) == "boolean",
        "expected a layer mask mapping names to booleans"
      )
    end
  end
end

local skipCharacter = {}
local skipGroup = {}

local function accepts(filter, item)
  if item.collidable == false then
    return false
  end
  if filter == nil then
    return not item.sensor
  end
  local mode = filter.sensors
  if item.sensor then
    if mode ~= "include" and mode ~= "only" then
      return false
    end
  elseif mode == "only" then
    return false
  end
  return item.handle ~= filter.ignore
    and (type(filter) ~= "table" or item.handle ~= rawget(filter, skipCharacter))
    and (type(filter) ~= "table" or not rawget(filter, skipGroup) or not filter[skipGroup][item.handle])
    and (filter.ignoreOwner == nil or not rawequal(filter.ignoreOwner, item.owner))
    and (filter.mask == nil or filter.mask[item.layer] == true)
end

function World:remove(handle)
  assert(self.solids, "Scene3D world was released")
  if self.sun and handle.owner == self.sun then return self.sun:remove(handle) end
  checkHandle(self, handle)
  local index = handle.index
  table.remove(self.solids, index)
  for i = index, #self.solids do
    self.solids[i].handle.index = i
  end
  if handle.drawIndex then
    table.remove(self.visible, handle.drawIndex)
    for i = handle.drawIndex, #self.visible do
      self.visible[i].drawIndex = i
    end
    handle.drawIndex = nil
    self.meshCount = nil
    if #self.visible == 0 and self.mesh then
      self.mesh:release()
      self.mesh = nil
    end
  end
  handle.world, handle.index, handle.spec = nil, nil, nil
end

function World:release()
  if not self.solids then
    return
  end
  assert(not self.drawing, "cannot release a world during its draw")
  for _, item in ipairs(self.solids) do
    item.handle.world, item.handle.index, item.handle.spec = nil, nil, nil
  end
  if self.fields then
    for i = #self.fields, 1, -1 do self.fields[i]:release() end
  end
  self.liveParticles, self.emitters = nil, nil
  if self.sun then self.sun:release() end
  if self.billboardBuffer then
    self.billboardBuffer.mesh:release()
  end
  self.billboardBuffer, self.paintRows = nil, nil
  for _, key in ipairs({ "mesh", "shader", "fogShader", "foliageShader", "fogFoliageShader", "shaderRamp", "fogShaderRamp", "foliageShaderRamp", "fogFoliageShaderRamp", "target", "fieldShader", "fieldFogShader", "paintMesh", "paintInstances", "waterShader", "fogWaterShader", "shoreDepth" }) do
    if self[key] then
      self[key]:release()
      self[key] = nil
    end
  end
  self.solids, self.visible = nil, nil
end

function World:addTerrain(field, material, collision)
  local item = { field = field, handle = {} }
  applyMaterial(item, material, "addTerrain")
  item.corners, item.faces, item.edges, item.bounds = terrain.geometry(field)
  return insert(self, item, item.handle, collision)
end

local stationary = { x = 0, y = 0, z = 0 }

-- A one-way rectangle accepts travel from its blocking side. For an upright
-- capsule the endpoint closest to that side determines whether it has cleared
-- the plane. This lets a jump through the back finish over several ticks.
local function planeVolume(plane, feet, delta, radius, height)
  local side = plane.side
  if side then
    local anchor = side > 0 and feet.y + radius or feet.y + height - radius
    if side * (anchor - plane.center.y) < 0 or side * delta.y > 0 then
      return
    end
  end
  local t, normal, depth = sweepBox(plane, feet, delta, radius, height)
  if t and side and side * normal.y < 0 then
    normal.y = -normal.y
  end
  return t, normal, depth
end

-- World-space bounds of a solid, cached on its record. A moved primitive
-- gets a new record, and a character clears its bounds when it moves.
-- Terrain is filled downward, so its bounds have no floor.
local function solidBounds(item)
  local bounds = item.queryBounds
  if bounds then
    return bounds
  end
  local shape = item.shape
  if shape then
    local feet, r = shape.feet, shape.radius
    bounds = {
      feet.x - r,
      feet.y,
      feet.z - r,
      feet.x + r,
      feet.y + shape.height,
      feet.z + r,
    }
  else
    bounds = { math.huge, math.huge, math.huge, -math.huge, -math.huge, -math.huge }
    for _, p in ipairs(item.field and item.bounds or item.corners) do
      bounds[1], bounds[4] = math.min(bounds[1], p.x), math.max(bounds[4], p.x)
      bounds[2], bounds[5] = math.min(bounds[2], p.y), math.max(bounds[5], p.y)
      bounds[3], bounds[6] = math.min(bounds[3], p.z), math.max(bounds[6], p.z)
    end
    if item.field then
      bounds[2] = -math.huge
    end
  end
  item.queryBounds = bounds
  return bounds
end

local function queryVolume(world, origin, delta, r, h, filter, sphere, contacts, preferFloor)
  assert(world.solids, "Scene3D world was released")
  checkPoint(delta)
  checkFilter(world, filter)
  -- Skip solids outside the box around the whole swept volume. Only a
  -- contact counts, so a solid that cannot touch the volume changes nothing.
  local pad = 1e-4 * (1 + r)
  local low = origin.y - (sphere and r or 0)
  local minX = math.min(origin.x, origin.x + delta.x) - r - pad
  local maxX = math.max(origin.x, origin.x + delta.x) + r + pad
  local minY = math.min(low, low + delta.y) - pad
  local maxY = math.max(low, low + delta.y) + h + pad
  local minZ = math.min(origin.z, origin.z + delta.z) - r - pad
  local maxZ = math.max(origin.z, origin.z + delta.z) + r + pad
  local best
  for _, box in ipairs(world.solids) do
    if accepts(filter, box) then
      local basis = box.basis
      assert(
        sphere or not basis or (basis.y.x == 0 and basis.y.y == 1 and basis.y.z == 0),
        "capsule queries require upright boxes, upright ramps, horizontal planes or terrain"
      )
      local b = solidBounds(box)
      if
        b[1] <= maxX
        and b[4] >= minX
        and b[2] <= maxY
        and b[5] >= minY
        and b[3] <= maxZ
        and b[6] >= minZ
      then
        local o, d = origin, delta
        if basis then
          o = offset(box.center, unrotate(basis, offset(origin, box.center, -1)), 1)
          d = unrotate(basis, delta)
        end
        if sphere then
          o = point(o.x, o.y - r, o.z)
        end
        local sweep = box.shape and capsuleQueries.character
          or box.field and terrain.sweep
          or box.slopeNormal and sweepRamp
          or box.plane and planeVolume
          or sweepBox
        local t, normal, penetration = sweep(box, o, d, r, h)
        if
          t
          and (
            contacts
            or not best
            or t < best.fraction
            or (t == best.fraction and penetration > best.penetration)
            or (
              preferFloor
              and t == best.fraction
              and penetration == best.penetration
              and normal.y > best.normal.y
            )
          )
        then
          local hit = {
            instance = box.handle,
            sensor = box.sensor == true,
            owner = box.owner,
            layer = box.layer,
            fraction = t,
            normal = basis and rotate(basis, normal) or normal,
            penetration = penetration,
          }
          if contacts then
            contacts[#contacts + 1] = hit
          else
            best = hit
          end
        end
      end
    end
  end
  return contacts or best
end

local function capsuleDimensions(shape)
  assert(isRecord(shape), "expected an upright capsule")
  local feet = checkPoint(shape.feet)
  local r, h = shape.radius, shape.height
  assert(
    finite(r) and r > 0 and finite(h) and h >= 2 * r,
    "capsule height must span its positive diameter"
  )
  return feet, r, h
end

function World:sweepCapsule(shape, delta, filter)
  local feet, r, h = capsuleDimensions(shape)
  return queryVolume(self, feet, delta, r, h, filter, false)
end

-- Directed adjacency lists express which surfaces connect, including stacked walkways.
function World:routeCapsule(shape, points, links, startId, goalId, filter)
  assert(self.solids, "Scene3D world was released")
  local _, radius, height = capsuleDimensions(shape)
  checkFilter(self, filter)
  local count = #points
  local function node(id)
    assert(type(id) == "number" and id % 1 == 0 and id >= 1 and id <= count, "invalid waypoint id")
    return id
  end
  node(startId)
  node(goalId)
  assert(#links == count, "each waypoint needs an adjacency list")
  for id, position in ipairs(points) do
    checkPoint(position)
    for _, neighbor in ipairs(links[id]) do
      node(neighbor)
    end
  end
  local distances, previous, visited = { [startId] = 0 }, {}, {}
  while true do
    local current
    for id = 1, count do
      if
        distances[id]
        and not visited[id]
        and (not current or distances[id] < distances[current])
      then
        current = id
      end
    end
    if not current then
      return nil
    end
    if current == goalId then
      local route = {}
      while current do
        table.insert(route, 1, current)
        current = previous[current]
      end
      return route
    end
    visited[current] = true
    local a = points[current]
    for _, id in ipairs(links[current]) do
      if not visited[id] then
        local b = points[id]
        local delta = point(b.x - a.x, b.y - a.y, b.z - a.z)
        local distance = distances[current] + math.sqrt(delta.x ^ 2 + delta.y ^ 2 + delta.z ^ 2)
        if not distances[id] or distance < distances[id] then
          local hit =
            self:sweepCapsule({ feet = a, radius = radius, height = height }, delta, filter)
          if not hit or hit.fraction == 1 then
            distances[id], previous[id] = distance, current
          end
        end
      end
    end
  end
end

-- Keep stable handles so removal is observable on the following poll.
function World:monitorSphere(radius, filter)
  assert(self.solids, "Scene3D world was released")
  assert(finite(radius) and radius > 0, "monitor radius must be finite and positive")
  checkFilter(self, filter)
  local previous, known = {}, {}
  local world = self
  return {
    update = function(_, center)
      local nextList, nextSet, entered, exited = {}, {}, {}, {}
      for _, contact in ipairs(world:overlapSphere(center, radius, filter)) do
        local handle = contact.instance
        nextList[#nextList + 1] = handle
        nextSet[handle] = true
        if not known[handle] then
          entered[#entered + 1] = handle
        end
      end
      for _, handle in ipairs(previous) do
        if not nextSet[handle] then
          exited[#exited + 1] = handle
        end
      end
      previous, known = nextList, nextSet
      return entered, exited
    end,
  }
end

local function supportAngle(maxDrop, maxSlopeAngle)
  assert(finite(maxDrop) and maxDrop >= 0, "support drop must be finite and nonnegative")
  local angle = maxSlopeAngle
  if angle == nil then
    angle = math.pi / 4
  end
  assert(
    finite(angle) and angle >= 0 and angle <= math.pi / 2,
    "support slope must be in [0, pi/2]"
  )
  return angle
end

local function supportBelow(world, shape, maxDrop, angle, filter)
  local feet, radius, height = capsuleDimensions(shape)
  -- A stationary overlap omits touching surfaces. Sweep down even for an exact-contact query.
  local distance = maxDrop == 0 and 1 or maxDrop
  local hit =
    queryVolume(world, feet, point(0, -distance, 0), radius, height, filter, false, nil, true)
  if not hit or hit.penetration > 0 then
    return nil
  end
  local gap, n = hit.fraction * distance, hit.normal
  if maxDrop == 0 and gap <= radius * 1e-12 then
    gap = 0
  end
  if gap > maxDrop or n.y <= 0 or n.y + 1e-12 < math.cos(angle) then
    return nil
  end
  return {
    instance = hit.instance,
    owner = hit.owner,
    layer = hit.layer,
    sensor = hit.sensor,
    gap = gap,
    normal = n,
    point = point(feet.x - radius * n.x, feet.y - gap + radius * (1 - n.y), feet.z - radius * n.z),
  }
end

function World:supportCapsule(shape, maxDrop, maxSlopeAngle, filter)
  return supportBelow(self, shape, maxDrop, supportAngle(maxDrop, maxSlopeAngle), filter)
end

function World:canResizeCapsule(shape, height, filter)
  local feet, radius, current = capsuleDimensions(shape)
  assert(finite(height) and height >= 2 * radius, "capsule height must span its positive diameter")
  if height <= current then
    assert(self.solids, "Scene3D world was released")
    checkFilter(self, filter)
    return true
  end
  -- Only the upper hemisphere adds volume as a feet-anchored capsule grows.
  local head = point(feet.x, feet.y + current - radius, feet.z)
  local hit = self:sweepSphere(head, radius, point(0, height - current, 0), filter)
  return not hit or hit.fraction == 1
end

function World:overlapCapsule(shape, filter)
  return self:sweepCapsule(shape, stationary, filter)
end

-- A capsule touching the upper edge of a flat tread has a rounded separation
-- normal. Classify the tread by its top face during the stair maneuver.
local function stepSupport(world, shape, drop, angle, filter, highest)
  local hit = supportBelow(world, shape, drop, math.pi / 2, filter)
  if not hit or hit.normal.y + 1e-12 >= math.cos(angle) then
    return hit
  end
  local solid = world.solids[hit.instance.index]
  if solid.shape or solid.field or solid.slopeNormal or solid.plane then
    return
  end
  local top = solid.hi.y
  local tolerance = shape.radius * 1e-10
  if top <= highest + tolerance and math.abs(hit.point.y - top) <= tolerance then
    return hit
  end
end

-- Retry a blocked horizontal move along a clear up/across/down path.
-- Only commit the alternate pose when all three legs reach a walkable higher surface.
local function tryStep(world, shape, delta, rise, angle, filter)
  if not stepSupport(world, shape, 0, angle, filter, shape.feet.y + rise) then
    return
  end
  local up = world:sweepCapsule(shape, point(0, rise, 0), filter)
  if up and up.fraction < 1 then
    return
  end
  local start = shape.feet
  local feet = point(start.x, start.y + rise, start.z)
  local raised = { feet = feet, radius = shape.radius, height = shape.height }
  local across = world:sweepCapsule(raised, delta, filter)
  if across and across.fraction < 1 then
    return
  end
  feet.x, feet.z = feet.x + delta.x, feet.z + delta.z
  local support = stepSupport(world, raised, rise, angle, filter, feet.y)
  if support and support.gap < rise then
    feet.y = feet.y - support.gap
    return feet, support
  end
end

function World:moveCapsule(shape, delta, filter, groundFollow)
  local angle
  if groundFollow ~= nil then
    assert(isRecord(groundFollow), "expected ground follow settings")
    angle = supportAngle(groundFollow.maxDrop, groundFollow.maxSlopeAngle)
    local rise = groundFollow.stepHeight
    assert(
      rise == nil or (finite(rise) and rise >= 0),
      "step height must be finite and nonnegative"
    )
  end
  assert(isRecord(shape), "expected an upright capsule")
  local start = checkPoint(shape.feet)
  checkPoint(delta)
  local feet = point(start.x, start.y, start.z)
  local travel = point(delta.x, delta.y, delta.z)
  local capsule = { feet = feet, radius = shape.radius, height = shape.height }
  local contacts = {}
  local exhausted = false
  for iteration = 1, 7 do
    local hit = self:sweepCapsule(capsule, travel, filter)
    if not hit then
      feet = checkPoint(offset(feet, travel, 1))
      break
    end
    -- Probe once after the sixth response. A clear tangent may still finish.
    if iteration == 7 then
      exhausted = true
      break
    end
    local previous = contacts[#contacts]
    contacts[#contacts + 1] = hit
    local n, t = hit.normal, hit.fraction
    local separation = hit.penetration
    if
      previous
      and t == 0
      and separation == 0
      and previous.instance == hit.instance
      and dot(previous.normal, n) > 1 - 1e-10
    then
      -- Roundoff can send nominally tangent travel back into the same face.
      separation = math.min(1e-8, capsule.radius * 1e-8)
    end
    feet.x = feet.x + travel.x * t + n.x * separation
    feet.y = feet.y + travel.y * t + n.y * separation
    feet.z = feet.z + travel.z * t + n.z * separation
    local inward = math.min(0, dot(travel, n))
    travel.x = (1 - t) * (travel.x - inward * n.x)
    travel.y = (1 - t) * (travel.y - inward * n.y)
    travel.z = (1 - t) * (travel.z - inward * n.z)
  end
  local support
  local stepped = false
  if
    not exhausted
    and groundFollow
    and groundFollow.stepHeight
    and groundFollow.stepHeight > 0
    and delta.y == 0
    and #contacts > 0
    and (feet.x ~= start.x + delta.x or feet.z ~= start.z + delta.z)
  then
    local stepFeet, landing = tryStep(self, shape, delta, groundFollow.stepHeight, angle, filter)
    if landing then
      feet, support, contacts, stepped = stepFeet, landing, {}, true
    end
  end
  if angle and not stepped and not exhausted and delta.y <= 0 then
    capsule.feet = feet
    if
      groundFollow.stepHeight
      and groundFollow.stepHeight > 0
      and delta.x == 0
      and delta.y == 0
      and delta.z == 0
    then
      support = stepSupport(
        self,
        capsule,
        groundFollow.maxDrop,
        angle,
        filter,
        feet.y + groundFollow.stepHeight
      )
    else
      support = supportBelow(self, capsule, groundFollow.maxDrop, angle, filter)
    end
    if support then
      feet.y = feet.y - support.gap
    end
  end
  return {
    feet = feet,
    support = support,
    stepped = stepped,
    displacement = offset(feet, start, -1),
    contacts = contacts,
    exhausted = exhausted,
  }
end

local Character = {}
Character.__index = Character

local function updateCharacter(item, feet, radius, height)
  local lo = checkPoint(point(feet.x, feet.y + radius, feet.z))
  local hi = checkPoint(point(feet.x, feet.y + (height - radius), feet.z))
  item.shape = { feet = point(feet.x, feet.y, feet.z), radius = radius, height = height }
  item.lo, item.hi = lo, hi
  item.queryBounds = nil
end

function World:addCharacter(spec)
  local feet, radius, height = capsuleDimensions(spec)
  local drop = spec.maxDrop
  if drop == nil then
    drop = 0
  end
  local angle = supportAngle(drop, spec.maxSlopeAngle)
  local step = spec.stepHeight
  assert(step == nil or (finite(step) and step >= 0), "step height must be finite and nonnegative")
  local item = {}
  updateCharacter(item, feet, radius, height)
  local handle = setmetatable({}, Character)
  handle.ground = { maxDrop = drop, maxSlopeAngle = angle, stepHeight = step }
  handle.selfFilter = { ignore = handle }
  return insert(self, item, handle, {
    owner = spec.owner,
    layer = spec.layer,
    sensor = spec.sensor,
    visible = false,
  })
end

local function characterItem(handle)
  local world = assert(handle.world, "cannot use a removed Scene3D character")
  return world.solids[handle.index]
end

local function characterFilter(handle, filter)
  if filter == nil then
    return handle.selfFilter
  end
  checkFilter(handle.world, filter)
  return {
    [skipCharacter] = handle,
    ignore = filter.ignore,
    ignoreOwner = filter.ignoreOwner,
    mask = filter.mask,
    sensors = filter.sensors,
  }
end

function Character:shape()
  local shape = characterItem(self).shape
  return { feet = copyPoint(shape.feet), height = shape.height, radius = shape.radius }
end

function Character:move(delta, grounded, filter)
  local item = characterItem(self)
  assert(grounded == nil or type(grounded) == "boolean", "grounded must be a boolean")
  local shape = item.shape
  local move = self.world:moveCapsule(
    shape,
    delta,
    characterFilter(self, filter),
    grounded and self.ground or nil
  )
  updateCharacter(item, move.feet, shape.radius, shape.height)
  return move
end

function Character:support(maxDrop, filter)
  local shape = characterItem(self).shape
  return self.world:supportCapsule(
    shape,
    maxDrop,
    self.ground.maxSlopeAngle,
    characterFilter(self, filter)
  )
end

-- Clip the whole group's translation before changing any placement.
function Primitive:translateWithRiders(delta, candidates)
  local world = assert(self.world, "cannot move a removed platform")
  checkPoint(delta)
  local riders, excluded = {}, { [self] = true }
  for _, body in ipairs(candidates) do
    checkHandle(world, body)
    assert(getmetatable(body) == Character, "expected a character rider")
    if not excluded[body] then
      local support = body:support(0)
      if support and support.instance == self then
        riders[#riders + 1] = body
        excluded[body] = true
      end
    end
  end
  local filter = { [skipGroup] = excluded }
  local fraction = 1
  for _, body in ipairs(riders) do
    local hit = world:sweepCapsule(characterItem(body).shape, delta, filter)
    if hit then
      fraction = math.min(fraction, hit.fraction)
    end
  end
  local function translated(position)
    return checkPoint(
      point(
        position.x + delta.x * fraction,
        position.y + delta.y * fraction,
        position.z + delta.z * fraction
      )
    )
  end
  self:setTransform({ center = translated(self.spec.center) })
  for _, body in ipairs(riders) do
    local item = characterItem(body)
    updateCharacter(item, translated(item.shape.feet), item.shape.radius, item.shape.height)
  end
  return fraction
end

-- Teleport the capsule, for example into or out of a vehicle. Unlike move, it
-- does not sweep, so it passes through anything between the two points.
function Character:place(feet, filter)
  local item = characterItem(self)
  checkPoint(feet)
  local shape = item.shape
  local placed = { feet = copyPoint(feet), radius = shape.radius, height = shape.height }
  if self.world:overlapCapsule(placed, characterFilter(self, filter)) then
    return false
  end
  updateCharacter(item, placed.feet, shape.radius, shape.height)
  return true
end

function Character:tryHeight(height, filter)
  local item = characterItem(self)
  local shape = item.shape
  if not self.world:canResizeCapsule(shape, height, characterFilter(self, filter)) then
    return false
  end
  updateCharacter(item, shape.feet, shape.radius, height)
  return true
end

local function querySphere(world, center, radius, delta, filter, contacts)
  checkPoint(center)
  assert(finite(radius) and radius > 0, "sphere radius must be finite and positive")
  return queryVolume(world, center, delta, radius, radius * 2, filter, true, contacts)
end

function World:sweepSphere(center, radius, delta, filter)
  return querySphere(self, center, radius, delta, filter)
end

function World:overlapSphere(center, radius, filter)
  return querySphere(self, center, radius, stationary, filter, {})
end

local function hitBox(box, origin, direction, limit)
  local enter, leave = -math.huge, limit
  local face, sign
  local slope = box.slopeNormal
  local slopeOffset
  if slope then
    slopeOffset = dot(slope, offset(origin, box.center, -1))
    local rate = dot(slope, direction)
    if rate < 0 then
      enter = -slopeOffset / rate
    elseif rate > 0 then
      leave = math.min(leave, -slopeOffset / rate)
    elseif slopeOffset > 0 then
      return
    end
  end
  for _, axis in ipairs(axes) do
    local o, d = origin[axis], direction[axis]
    if d == 0 then
      if o < box.lo[axis] or o > box.hi[axis] then
        return
      end
    else
      local a, b = (box.lo[axis] - o) / d, (box.hi[axis] - o) / d
      if a > b then
        a, b = b, a
      end
      if a > enter then
        enter, face, sign = a, axis, d > 0 and -1 or 1
      end
      leave = math.min(leave, b)
      if leave < math.max(enter, 0) then
        return
      end
    end
  end
  if leave < math.max(enter, 0) then
    return
  end
  local normal = point(0, 0, 0)
  if enter > 0 then
    if not face then
      return enter, point(slope.x, slope.y, 0), false
    end
    normal[face] = sign
    return enter, normal, false
  end
  -- On a closed box, the origin itself determines a zero-distance contact.
  for _, axis in ipairs(axes) do
    if origin[axis] == box.lo[axis] or origin[axis] == box.hi[axis] then
      normal[axis] = origin[axis] == box.lo[axis] and -1 or 1
      return 0, normal, false
    end
  end
  if slope and slopeOffset == 0 then
    return 0, point(slope.x, slope.y, 0), false
  end
  return 0, normal, true
end

function World:raycast(ray, maxDistance, filter)
  assert(self.solids, "Scene3D world was released")
  assert(isRecord(ray), "raycast expects a ray with origin and direction")
  assert(
    finite(maxDistance) and maxDistance >= 0,
    "raycast.maxDistance must be finite and nonnegative"
  )
  local origin = checkPoint(ray.origin, "raycast.origin needs finite x, y, z")
  local direction = unit(
    checkPoint(ray.direction, "raycast.direction needs finite x, y, z"),
    "raycast.direction must be nonzero"
  )
  checkFilter(self, filter)
  local best
  for _, box in ipairs(self.solids) do
    if accepts(filter, box) then
      local o, d = origin, direction
      if box.basis then
        o = offset(box.center, unrotate(box.basis, offset(origin, box.center, -1)), 1)
        d = unrotate(box.basis, direction)
      end
      local limit = best and best.distance or maxDistance
      local distance, normal, inside
      if box.shape then
        distance, normal, inside = capsuleQueries.rayCharacter(box, o, d, limit)
      elseif box.field then
        distance, normal, inside = terrain.hit(box.field, o, d, limit)
      else
        if not box.side or (box.side * (o.y - box.center.y) >= 0 and box.side * d.y < 0) then
          distance, normal, inside = hitBox(box, o, d, limit)
        end
        if distance and box.plane then
          normal, inside = point(0, d.y > 0 and -1 or 1, 0), false
        end
      end
      if distance and (not best or distance < best.distance) then
        if box.basis then
          normal = rotate(box.basis, normal)
        end
        best = {
          instance = box.handle,
          sensor = box.sensor == true,
          owner = box.owner,
          layer = box.layer,
          distance = distance,
          normal = normal,
          inside = inside,
          point = offset(origin, direction, distance),
        }
      end
    end
  end
  return best
end

local function drawEdge(camera, a, b)
  a, b = offset(a, camera.eye, -1), offset(b, camera.eye, -1)
  local za, zb = dot(a, camera.forward), dot(b, camera.forward)
  local near = camera.near
  if za < near and zb < near then
    return
  end
  if za < near or zb < near then
    local cut = offset(a, offset(b, a, -1), (za - near) / (za - zb))
    if za < near then
      a, za = cut, near
    else
      b, zb = cut, near
    end
  end
  local ax, ay = screenPosition(camera, a, za)
  local bx, by = screenPosition(camera, b, zb)
  love.graphics.line(ax, ay, bx, by)
end

local edges = {
  { 1, 2 },
  { 3, 4 },
  { 5, 6 },
  { 7, 8 },
  { 1, 3 },
  { 2, 4 },
  { 5, 7 },
  { 6, 8 },
  { 1, 5 },
  { 2, 6 },
  { 3, 7 },
  { 4, 8 },
}

local rampEdges =
  { { 1, 2 }, { 2, 4 }, { 4, 1 }, { 5, 6 }, { 6, 8 }, { 8, 5 }, { 1, 5 }, { 2, 6 }, { 4, 8 } }

local function drawBoxes(world, camera)
  love.graphics.intersectScissor(camera.x, camera.y, camera.width, camera.height)
  for _, handle in ipairs(world.visible) do
    local box = world.solids[handle.index]
    for _, edge in ipairs(box.edges or (box.slopeNormal and rampEdges or edges)) do
      drawEdge(camera, box.corners[edge[1]], box.corners[edge[2]])
    end
  end
end

-- Keep homogeneous W until rasterization so intersecting triangles have
-- consistent depth under perspective. LÖVE's projection supplies target Y orientation.
local projectionSource = [[
#ifdef SCENE_FOG
varying highp vec3 fogOffset;
varying highp float fogDepth;
#endif
extern highp vec3 eye;
extern highp vec3 forwardAxis;
extern vec3 rightAxis, upAxis;
extern vec2 targetCenter, pixelScale;
extern float perspective, nearPlane, orthoFar;
#ifdef SCENE_WATER
varying highp float waterDistance;
varying highp vec3 waterOffset;
#endif
vec4 projectWorld(mat4 transformProjection, vec3 position3d) {
  vec3 delta = position3d - eye;
  float z = dot(delta, forwardAxis);
#ifdef SCENE_FOG
  fogDepth = z;
  fogOffset = delta;
#endif
#ifdef SCENE_WATER
  waterDistance = z;
  waterOffset = delta;
#endif
  float w = mix(1.0, z, perspective);
  vec2 plane = vec2(dot(delta, rightAxis), -dot(delta, upAxis));
  vec2 pixel = targetCenter * w + plane * pixelScale;
  vec4 clip = transformProjection * vec4(pixel, 0.0, w);
  clip.z = mix(2.0 * z / orthoFar - 1.0, z - 2.0 * nearPlane, perspective);
  return clip;
}
]]
local vertexShader = projectionSource .. [[
#ifdef SCENE_DAYLIGHT
attribute vec3 SurfaceNormal;
varying highp vec3 daylightPoint, daylightNormal;
#endif
#ifdef SCENE_RAMP
#ifndef SCENE_FOLIAGE
attribute vec3 VertexNormal;
#endif
varying highp vec3 rampNormal, rampView;
#endif
attribute vec4 FaceEdges;
attribute vec2 MaterialStyle;
varying vec4 edgeDistances;
varying vec2 style;
varying vec2 spriteLocalUV;
extern vec3 uprightRight;
extern bool stackEnabled, paintEnabled, meshEnabled, batchEnabled, lineBatchEnabled;
extern vec4 meshRowX, meshRowY, meshRowZ;
extern vec3 paintOrigin, paintRight, paintDown;
extern bool paintInstanced;
attribute vec4 PaintOriginOpacity;
attribute vec3 PaintHorizontal, PaintVertical;
varying float paintAlpha;
attribute vec2 BillboardLocalUV;
extern vec2 swayLean;
extern vec3 swayWave;
extern vec4 stackOriginHeight, stackBasis;
#ifdef SCENE_WATER
// Five swells, each with its direction on X/Z and wave number, then its
// height and phase. The water's center on X/Z, then the sum of the heights.
extern vec3 swellWave[5];
extern vec2 swellLiftPhase[5];
extern vec3 swellCenter;
varying float waveLift;
#endif
vec4 position(mat4 transformProjection, vec4 vertex) {
  spriteLocalUV = stackEnabled ? vec2(vertex.x + 0.5, 0.5 - vertex.z) : BillboardLocalUV;
  edgeDistances = FaceEdges;
  style = MaterialStyle;
  vec3 position3d = vertex.xyz;
  paintAlpha = 1.0;
  if (paintEnabled) {
    if (paintInstanced) {
      position3d = PaintOriginOpacity.xyz + vertex.x * PaintHorizontal + vertex.y * PaintVertical;
      paintAlpha = PaintOriginOpacity.w;
    } else {
      position3d = paintOrigin + vertex.x * paintRight + vertex.y * paintDown;
    }
  }
  if (lineBatchEnabled) {
    vec3 start = PaintOriginOpacity.xyz;
    vec3 finish = PaintHorizontal;
    vec3 sight = perspective > 0.5 ? start - eye : forwardAxis;
    vec3 side = cross(finish - start, sight);
    float len = length(side);
    position3d = mix(start, finish, vertex.y);
    if (len > 0.0) position3d += side / len * (vertex.x * PaintOriginOpacity.w);
  }
  if (batchEnabled) {
    if (any(notEqual(swayLean, vec2(0.0)))) {
      float wave = 0.65 + 0.35 * sin(dot(vertex.xz, swayWave.xy) - swayWave.z);
      position3d.xz += swayLean * (BillboardLocalUV.y * wave);
    }
    position3d += BillboardLocalUV.x * uprightRight;
    position3d.y += BillboardLocalUV.y;
  }
  if (stackEnabled) {
    position3d = stackOriginHeight.xyz + vec3(
      vertex.x * stackBasis.x + vertex.z * stackBasis.z,
      vertex.y * stackOriginHeight.w,
      vertex.x * stackBasis.y + vertex.z * stackBasis.w);
  }
  if (meshEnabled) {
    vec4 localPoint = vec4(vertex.xyz, 1.0);
    position3d = vec3(dot(localPoint, meshRowX), dot(localPoint, meshRowY), dot(localPoint, meshRowZ));
#ifdef SCENE_RAMP
    vec3 a = meshRowX.xyz, b = meshRowY.xyz, c = meshRowZ.xyz;
    rampNormal = sign(dot(a, cross(b,c))) * vec3(dot(cross(b,c), VertexNormal),
      dot(cross(c,a), VertexNormal), dot(cross(a,b), VertexNormal));
    rampView = mix(-forwardAxis, eye - position3d, perspective);
#endif
  }
#ifdef SCENE_WATER
  vec2 fromCenter = position3d.xz - swellCenter.xy;
  float lift = 0.0;
  for (int i = 0; i < 5; i++) {
    vec3 wave = swellWave[i];
    lift += swellLiftPhase[i].x * sin(wave.z * dot(fromCenter, wave.xy) - swellLiftPhase[i].y);
  }
  position3d.y += lift;
  waveLift = swellCenter.z > 0.0 ? lift / swellCenter.z : 0.0;
#endif
#ifdef SCENE_FOLIAGE
  if (foliageEnabled) position3d = placeLeaf(vertex.xyz, VertexTexCoord.xy, position3d,
    meshRowX, meshRowY, meshRowZ, rightAxis, upAxis, forwardAxis);
#endif
#ifdef SCENE_DAYLIGHT
  daylightPoint = position3d;
  daylightNormal = SurfaceNormal;
#endif
  return projectWorld(transformProjection, position3d);
}
]]

-- Each flat-colored face owns four vertices and shares its diagonal.
local faces = {
  { 1, 2, 4, 3, 0.70 },
  { 5, 7, 8, 6, 0.70 },
  { 1, 3, 7, 5, 0.85 },
  { 2, 6, 8, 4, 0.85 },
  { 1, 5, 6, 2, 0.55 },
  { 3, 4, 8, 7, 1.00 },
}
local rampFaces = {
  { 1, 2, 4, 0.70 },
  { 5, 8, 6, 0.70 },
  { 2, 6, 8, 4, 0.85 },
  { 1, 5, 6, 2, 0.55 },
  { 1, 4, 8, 5, 1.00 },
}
local format = {
  { "VertexPosition", "float", 3 },
  { "VertexColor", "byte", 4 },
  { "FaceEdges", "float", 4 },
  { "MaterialStyle", "float", 2 },
}

local function faceDistances(p, corners, face, count)
  local distances = {}
  for i = 1, count do
    local a, b = corners[face[i]], corners[face[i % count + 1]]
    local perpendicular = cross(offset(p, a, -1), unit(offset(b, a, -1)))
    distances[i] = math.sqrt(dot(perpendicular, perpendicular))
  end
  return distances
end

local function appendSolid(vertices, indices, box, daylight)
  if box.field and box.outlineWidth == 0 and not daylight then
    local base = #vertices
    local color = box.color
    for _, p in ipairs(box.corners) do
      vertices[#vertices + 1] =
        { p.x, p.y, p.z, color[1], color[2], color[3], 1, 0, 0, 0, 0, 0, box.ditherLevels }
    end
    for _, face in ipairs(box.faces) do
      for i = 1, 3 do
        indices[#indices + 1] = base + face[i]
      end
    end
    return
  end
  for _, face in ipairs(box.faces or (box.slopeNormal and rampFaces or faces)) do
    local base = #vertices
    local count = #face - 1
    local shade = daylight and 1 or face[#face]
    local normal
    if daylight then
      local a,b,c = box.corners[face[1]],box.corners[face[2]],box.corners[face[3]]
      normal = unit(cross(offset(b,a,-1),offset(c,a,-1)))
      if (box.field and normal.y < 0) or (not box.field and dot(normal,offset(a,box.center,-1)) < 0) then
        normal = point(-normal.x,-normal.y,-normal.z)
      end
    end
    for i = 1, count do
      local p = box.corners[face[i]]
      local color = box.color
      local edges = box.outlineWidth > 0 and faceDistances(p, box.corners, face, count) or {}
      vertices[#vertices + 1] = {
        p.x,
        p.y,
        p.z,
        color[1] * shade,
        color[2] * shade,
        color[3] * shade,
        1,
        edges[1] or 0,
        edges[2] or 0,
        edges[3] or 0,
        edges[4] or edges[1] or 0,
        box.outlineWidth,
        box.ditherLevels,
      }
      if normal then
        local v = vertices[#vertices]
        v[14],v[15],v[16] = normal.x,normal.y,normal.z
      end
    end
    for _, i in ipairs(count == 3 and { 1, 2, 3 } or { 1, 2, 3, 1, 3, 4 }) do
      indices[#indices + 1] = base + i
    end
  end
end

local daylightFormat = {format[1],format[2],format[3],format[4],{"SurfaceNormal","float",3}}

local function solidMesh(world)
  if world.meshCount == #world.visible then
    return world.mesh
  end
  local vertices, indices = {}, {}
  for _, handle in ipairs(world.visible) do
    appendSolid(vertices, indices, world.solids[handle.index], world.sun)
  end
  local mesh = love.graphics.newMesh(world.sun and daylightFormat or format, vertices, "triangles", "static")
  mesh:setVertexMap(indices)
  if world.mesh then
    world.mesh:release()
  end
  world.mesh, world.meshCount = mesh, #world.visible
  return mesh
end

local function sendPoint(shader, name, p)
  shader:send(name, { p.x, p.y, p.z })
end

-- Alpha-cutout art writes depth only for surviving texels.
local fogSource = [[
#ifdef SCENE_FOG
extern vec4 fogRange;
extern vec4 fogNear, fogMiddle, fogFar;
extern bool groundFog;
extern highp float inverseVisibility;
extern highp vec2 extinction;
highp float fogColumn() {
  highp float k = extinction.y;
  highp float y0 = eye.y, y1 = y0 + fogOffset.y;
  highp float lo = min(y0, y1), hi = max(y0, y1);
  if (k == 0. || hi <= 0.) return 1.;
  // Density stays constant below zero and decays exponentially above it.
  highp float above = hi - max(0., lo);
  highp float a = k * above;
  highp float mean = exp(-k * max(0., lo));
  mean *= a < .001 ? 1. - .5*a : (1. - exp(-a)) / a;
  return lo >= 0. ? mean : (above * mean - lo) / (hi - lo);
}
vec3 shadeFog(vec3 rgb, vec2 screen) {
  if (inverseVisibility > 0.) {
    highp float range = length(fogOffset) * inverseVisibility;
    if (range >= 1.) discard;
    if (range > .75) {
      vec2 cell = mod(floor(screen), 4.);
      vec2 lo = mod(cell, 2.), hi = floor(cell * .5);
      float low = 2.*lo.x + 3.*lo.y - 4.*lo.x*lo.y;
      float high = 2.*hi.x + 3.*hi.y - 4.*hi.x*hi.y;
      if (smoothstep(.75, 1., range) > (4.*low + high + .5) / 16.) discard;
    }
  }
  highp float distanceToEye = groundFog ? length(fogOffset.xz) : fogDepth;
  vec2 t = clamp((vec2(distanceToEye) - fogRange.xz) * fogRange.yw, 0.0, 1.0);
  if (groundFog) t = t*t*(3. - 2.*t);
  vec4 stop = mix(mix(fogNear, fogMiddle, t.x), fogFar, t.y);
  if (extinction.x >= 0.) {
    highp float opticalDepth = extinction.x * length(fogOffset) * fogColumn();
    stop.a *= 1. - exp(-opticalDepth);
  }
  return mix(rgb, stop.rgb, stop.a);
}
#else
#define shadeFog(rgb, screen) (rgb)
#endif
]]

local cutoutShader = [[
#ifdef SCENE_DAYLIGHT
varying highp vec3 daylightPoint, daylightNormal;
#endif
#ifdef SCENE_RAMP
extern bool rampEnabled;
extern Image rampTexture;
extern vec3 rampLight;
varying highp vec3 rampNormal, rampView;
#endif
varying vec4 edgeDistances;
varying vec2 style;
varying vec2 spriteLocalUV;
#ifdef SCENE_FOG
varying highp vec3 fogOffset;
varying highp float fogDepth;
#endif
extern bool solidGeometry, paintEnabled, meshEnabled, meshOpaque;
varying float paintAlpha;
extern vec2 spriteStyle;
extern vec4 outlineUV; // local offset per axis, then atlas UV span per local unit
#ifdef SCENE_FOG
extern highp vec3 eye;
#endif
]] .. fogSource .. [[
#ifdef SCENE_WATER
varying highp float waterDistance;
varying highp vec3 waterOffset;
#ifndef SCENE_FOG
extern highp vec3 eye;
#endif
extern highp vec3 forwardAxis;
extern LOVE_HIGHP_OR_MEDIUMP Image sceneDepth;
extern LOVE_HIGHP_OR_MEDIUMP vec2 depthScale, sceneSize;
extern vec3 shoreFoam; // foam depth on flat ground, clear depth, daylight
extern vec4 waveFlow; // wind direction on X/Z, wave scroll, wind strength
extern vec4 waveDrift; // drift of the bending pull, then of the calm and choppy patches
extern float crossScroll; // scroll of the slanted crest layer, wrapped at its own tile
extern Image waveNoise, wavePull;
// Height of the swell at this point, from -1 in a trough to 1 on a crest.
varying float waveLift;
extern bool waterDepthOnly;
// LOVE's GLSL 1 Texel has default-precision parameters, which cannot hold a
// far depth on OpenGL ES. Call the built-in sampler, then restore the alias
// that lets effect() name its sampler texture.
#ifdef texture
#undef texture
#define SCENE_WATER_ALIAS
#endif
LOVE_HIGHP_OR_MEDIUMP float sceneDepthAt(LOVE_HIGHP_OR_MEDIUMP vec2 at) {
#if __VERSION__ >= 130
  return texture(sceneDepth, at).r;
#else
  return texture2D(sceneDepth, at).r;
#endif
}
#ifdef SCENE_WATER_ALIAS
#define texture love_texture
#endif
vec4 shadeWater(vec4 water, vec2 screen) {
  // The depth pass writes the moving surface without reading the scene.
  if (waterDepthOnly) return vec4(0.0);
  LOVE_HIGHP_OR_MEDIUMP float d = sceneDepthAt(screen / sceneSize);
  LOVE_HIGHP_OR_MEDIUMP float behind =
    depthScale.y > 0.5 ? depthScale.x / max(1.0 - d, 1e-7) : depthScale.x * d;
  // Distance along the view from the surface to whatever lies under it.
  highp float thickness = behind - waterDistance;
  // The point under the water, relative to the eye. Its slope across
  // neighboring pixels says whether the ground is flat or steep.
  highp vec3 under = depthScale.y > 0.5
    ? waterOffset * (behind / max(waterDistance, 1e-4))
    : waterOffset + forwardAxis * thickness;
  float groundFacing = 1.0;
#if !defined(GL_ES) || __VERSION__ >= 300 || defined(GL_OES_standard_derivatives)
  highp vec3 across = cross(dFdx(under), dFdy(under));
  groundFacing = abs(across.y) / max(length(across), 1e-6);
#endif
  if (thickness <= 0.0) discard;
  // Steep faces such as posts and rocks keep foam deeper than a flat shore,
  // so both show a band of similar width.
  float foamDepth = mix(shoreFoam.x * 3.5, shoreFoam.x, groundFacing);
  float shade = smoothstep(0.0, max(shoreFoam.y, 1e-4), thickness);
  vec3 rgb = mix(vec3(0.30, 0.78, 0.74), water.rgb, shade);
  // Swell crests catch more light and troughs fall darker, in flat steps:
  // about a fifth of the water is lit as crest and a sixth shaded as trough.
  rgb *= 1.0 + 0.1 * step(0.27, waveLift) - 0.07 * step(waveLift, -0.35);
  // Waves: a noise pattern of dashes across the wind, drifting downwind and
  // bent by a slower pull. Its tile covers 13.3 units of water. A second,
  // finer copy runs at an angle to the wind and is bent the other way, so
  // the two never line up into a repeating tile. Coordinates wrap before
  // sampling so that medium-precision texture lookups stay exact far from
  // the origin.
  highp vec2 p = eye.xz + waterOffset.xz;
  vec2 wind = waveFlow.xy;
  vec2 slant = vec2(wind.x * 0.93 - wind.y * 0.37, wind.x * 0.37 + wind.y * 0.93);
  highp vec2 lane = vec2(dot(p, vec2(-wind.y, wind.x)), dot(p, wind));
  highp vec2 slantLane = vec2(dot(p, vec2(-slant.y, slant.x)), dot(p, slant));
  // The pull shifts the pattern by up to 1.3 units across the wind and 0.7
  // units along it.
  vec2 bend = (Texel(wavePull, fract(p * 0.1 + waveDrift.xy)).xy * 2.0 - 1.0) * vec2(0.1, 0.05);
  highp vec2 waveAt = fract(lane * 0.075 + vec2(bend.x, bend.y - waveFlow.z));
  highp vec2 crossAt = fract(slantLane * 0.1 - vec2(bend.x, bend.y) * 1.25 - vec2(0.0, crossScroll));
  // The pattern averages 0.506 with a spread of 0.089. The blend maps that
  // to an average of 0.513 and a spread of 0.076, which the crest thresholds
  // below were tuned for.
  float wave = 0.513 + (Texel(waveNoise, waveAt).r - 0.506
    + 0.6 * (Texel(waveNoise, crossAt).r - 0.506)) * 0.735;
  // Broad patches of calmer and choppier water drift with the wind.
  float chop = Texel(wavePull, fract(p * 0.021 + waveDrift.zw)).x - 0.5;
  // Open water shows only the highest crests. As the water thins toward the
  // ground the threshold falls, so the crests merge into solid foam.
  float crest = (mix(0.7, 0.66, waveFlow.w) + 0.14 * chop - 0.04 * max(waveLift - 0.35, 0.0))
    * clamp(thickness / foamDepth, 0.0, 1.0);
  float foam = smoothstep(crest - 0.015, crest + 0.015, wave);
  vec3 froth = vec3(0.97, 0.97, 0.9) * (0.6 + 0.4 * clamp(shoreFoam.z, 0.0, 1.0));
  rgb = mix(rgb, froth, foam);
  float alpha = mix(0.45, 1.0, shade);
  return vec4(shadeFog(rgb, screen), max(alpha, foam));
}
#endif
float neighborAlpha(Image texture, vec2 uv, vec2 delta) {
  vec2 p = spriteLocalUV + delta;
  if (any(lessThan(p, vec2(0.0))) || any(greaterThanEqual(p, vec2(1.0)))) return 0.0;
  return Texel(texture, uv + delta * outlineUV.zw).a;
}
vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen) {
#ifdef SCENE_WATER
  return shadeWater(Texel(texture, uv) * color, screen);
#else
#ifdef SCENE_FOLIAGE
  if (foliageEnabled) {
    vec3 leaf = shadeLeaf(uv);
#ifdef SCENE_DAYLIGHT
    leaf *= mix(vec3(.55,.63,.72),vec3(1.),sunlight(daylightPoint,normalize(canopyNormal)));
#endif
    return vec4(shadeFog(leaf,screen),1.);
  }
#endif
  vec4 sampleColor = Texel(texture, uv) * color;
  if (paintEnabled) return vec4(shadeFog(sampleColor.rgb, screen), sampleColor.a * paintAlpha);
  if (sampleColor.a < 0.5 && !(meshEnabled && meshOpaque)) discard;
  vec3 rgb = sampleColor.rgb;
#ifdef SCENE_DAYLIGHT
  if (solidGeometry) {
    vec3 n = normalize(daylightNormal);
    rgb *= daylightColor * (.35+.65*max(dot(n,sun),0.));
    rgb *= mix(vec3(.55,.63,.72),vec3(1.),sunlight(daylightPoint,n));
  }
#endif
#ifdef SCENE_RAMP
  if (meshEnabled && rampEnabled) {
    vec3 n = normalize(rampNormal);
    float facing = dot(n, normalize(rampView));
    float diffuse = all(equal(rampLight, vec3(0.0))) ? facing : dot(n, rampLight);
    vec2 angles = vec2(diffuse, facing);
    rgb *= Texel(rampTexture, clamp(0.5 + 0.5 * angles, 0.0, 1.0)).rgb;
  }
#endif
  vec2 material = solidGeometry ? style : spriteStyle;
  if (material.y >= 2.0) {
    vec2 cell = mod(floor(screen), 2.0);
    float threshold = (2.0 * cell.x + 3.0 * cell.y - 4.0 * cell.x * cell.y + 0.5) / 4.0;
    rgb = floor(rgb * (material.y - 1.0) + threshold) / (material.y - 1.0);
  }
  if (material.x > 0.0) {
    if (solidGeometry) {
      if (min(min(edgeDistances.x, edgeDistances.y), min(edgeDistances.z, edgeDistances.w)) < material.x)
        rgb = vec3(0.0);
    } else {
      vec2 dx = vec2(outlineUV.x, 0.0), dy = vec2(0.0, outlineUV.y);
      float a = min(neighborAlpha(texture, uv, dx), neighborAlpha(texture, uv, -dx));
      a = min(a, min(neighborAlpha(texture, uv, dy), neighborAlpha(texture, uv, -dy)));
      if (a < 0.5) rgb = vec3(0.0);
    }
  }
  return vec4(shadeFog(rgb, screen), 1.0);
#endif
}
]]

local Frame = {}
Frame.__index = Frame

function Frame:background(draw)
  assert(self.items, "background belongs to the current draw callback")
  assert(type(draw) == "function" and not self.sky, "expected one background callback per view")
  self.sky = draw
end

function Frame:billboardAt(position, style, art)
  assert(self.items, "billboardAt belongs to the current draw callback")
  local p = checkPoint(position)
  local scale, opacity = style.scale or 1, style.opacity or 1
  assert(finite(scale) and scale > 0, "paint scale must be positive")
  assert(finite(opacity) and opacity >= 0 and opacity <= 1, "paint opacity must be in [0,1]")
  local camera = self.camera
  local facing = style.facing or "camera"
  local right, down = camera.right, camera.up
  if facing == "ground" then
    right, down = point(1, 0, 0), point(0, 0, 1)
  elseif facing == "upright" then
    down = point(0, 1, 0)
    right = camera.uprightRight
  else
    assert(facing == "camera", "expected camera, upright or ground facing")
  end
  local transient = type(art) == "function"
  if transient then
    art = billboardArt(art)
  end
  assert(painter.isArt(art), "expected painted art or a painter callback")
  local radius = art.radius * scale
  local depth = sphereDepth(camera, p.x, p.y, p.z, radius)
  if not depth then
    return
  end
  local sign = facing == "ground" and 1 or -1
  local angle = style.rotation or 0
  local c, s = scale, 0
  if angle ~= 0 then
    c, s = scale * math.cos(angle), scale * math.sin(angle)
  end
  local items = self.paint
  items[#items + 1] = {
    art = art,
    transient = transient,
    position = point(p.x, p.y, p.z),
    right = point(right.x*c + down.x*s*sign, right.y*c + down.y*s*sign, right.z*c + down.z*s*sign),
    down = point(down.x*c*sign - right.x*s, down.y*c*sign - right.y*s, down.z*c*sign - right.z*s),
    opacity = opacity,
    depth = depth,
    radius = radius,
    order = #items + 1,
  }
end

-- Use the plane containing the eye and both endpoints to orient a world-space ribbon.
function Frame:line3D(from, to, style)
  assert(self.items, "line3D belongs to the current draw callback")
  checkPoint(from)
  checkPoint(to)
  local width = style.width
  assert(finite(width) and width > 0, "line width must be finite and positive")
  local item = { image = style.image }
  if style.color ~= nil then
    applyMaterial(item, nil, "line3D", style.color)
  end
  local dx, dy, dz = to.x - from.x, to.y - from.y, to.z - from.z
  local radius = (math.abs(dx) + math.abs(dy) + math.abs(dz) + width) / 2
  if not sphereDepth(self.camera, from.x + dx / 2, from.y + dy / 2, from.z + dz / 2, radius) then
    return
  end
  local direction = offset(to, from, -1)
  local view = self.camera.perspective and offset(from, self.camera.eye, -1) or self.camera.forward
  local side = cross(direction, view)
  local length = math.sqrt(dot(side, side))
  if length == 0 then
    return
  end
  local half = width / (2 * length)
  item.corners = {
    offset(from, side, -half),
    offset(from, side, half),
    offset(to, side, -half),
    offset(to, side, half),
  }
  self.items[#self.items + 1] = item
end

local function submitBillboard(self, image, position, style, cell, turn)
  assert(self.items, "billboard submissions belong to the current draw callback")
  checkPoint(position)
  assert(finite(style.height) and style.height > 0, "billboard height must be positive")
  local anchor = style.anchor or "feet"
  local facing = style.facing or "camera"
  assert(anchor == "feet" or anchor == "center", "expected feet or center anchor")
  assert(facing == "camera" or facing == "upright", "expected camera or upright facing")
  local width, height = image:getDimensions()
  local camera = self.camera
  local right, up = camera.right, camera.up
  if facing == "upright" then
    up = point(0, 1, 0)
    right = camera.uprightRight
  end
  local halfWidth = style.height * (cell and cell.aspect or width / height) / 2
  local bottom = offset(position, up, anchor == "center" and -style.height / 2 or 0)
  if turn then
    local center = offset(bottom, up, style.height / 2)
    local c, s = math.cos(turn), math.sin(turn)
    right, up =
      point(right.x * c - up.x * s, right.y * c - up.y * s, right.z * c - up.z * s),
      point(right.x * s + up.x * c, right.y * s + up.y * c, right.z * s + up.z * c)
    bottom = offset(center, up, -style.height / 2)
  end
  local top = offset(bottom, up, style.height)
  if style.tipOffset then top = offset(top, checkPoint(style.tipOffset), 1) end
  local corners = {
    offset(top, right, -halfWidth),
    offset(top, right, halfWidth),
    offset(bottom, right, -halfWidth),
    offset(bottom, right, halfWidth),
  }
  local item = { image = image, corners = corners, cell = cell }
  if style.material ~= nil then
    applyMaterial(item, style.material, "billboard")
    item.outlineUV = {
      item.outlineWidth / (2 * halfWidth),
      item.outlineWidth / style.height,
      cell and cell.spanU or 1,
      cell and cell.spanV or 1,
    }
  end
  self.items[#self.items + 1] = item
end

function Frame:billboard(image, position, style)
  submitBillboard(self, image, position, style)
end

local spriteFormat = { { "VertexPosition", "float", 3 }, { "VertexTexCoord", "float", 2 } }
local spriteUV = { { 0, 0 }, { 1, 0 }, { 0, 1 }, { 1, 1 } }

local StackAsset = {}
StackAsset.__index = StackAsset

local function positiveInteger(value)
  return finite(value) and value >= 1 and value == math.floor(value)
end

local Directional = {}

---@param image Image
---@param layout SceneDirectionalLayout
---@return SceneDirectionalAsset
local function directionalSprite(image, layout)
  assert(isRecord(layout), "directionalSprite expects a layout")
  local rows = layout.rows
  if rows == nil then
    rows = { { elevation = 0, directions = layout.directions } }
  else
    assert(layout.directions == nil, "choose directions or rows")
  end
  assert(type(rows) == "table" and #rows > 0, "expected directional sprite rows")
  local columns = 0
  local bands = {}
  for i, row in ipairs(rows) do
    local angle = row.elevation
    assert(finite(angle) and math.abs(angle) <= math.pi / 2, "invalid viewing elevation")
    assert(i == 1 or angle > rows[i - 1].elevation, "elevations must increase down the sheet")
    assert(positiveInteger(row.directions), "expected a positive direction count")
    assert(row.rotate == nil or type(row.rotate) == "boolean", "rotate must be boolean")
    assert(not row.rotate or row.directions == 1, "heading rotation requires a single view")
    local rotate = row.rotate
    if rotate == nil then
      rotate = row.directions == 1 and math.abs(angle) == math.pi / 2
    end
    bands[i] = { elevation = angle, count = row.directions, rotate = rotate, cells = {} }
    columns = math.max(columns, row.directions)
  end
  if layout.columns ~= nil then
    assert(
      positiveInteger(layout.columns) and layout.columns >= columns,
      "insufficient atlas columns"
    )
    columns = layout.columns
  end
  local w, h = image:getPixelDimensions()
  assert(w % columns == 0 and h % #bands == 0, "directional grid must divide image dimensions")
  for i, band in ipairs(bands) do
    for j = 1, band.count do
      band.cells[j] = {
        u = (j - 1) / columns + 0.5 / w,
        v = (i - 1) / #bands + 0.5 / h,
        spanU = 1 / columns - 1 / w,
        spanV = 1 / #bands - 1 / h,
        aspect = (w / columns) / (h / #bands),
      }
    end
  end
  return setmetatable({ image = image, bands = bands }, Directional)
end

function Frame:directional(asset, pose, style)
  assert(
    self.items and getmetatable(asset) == Directional,
    "expected active frame and directional sprite"
  )
  local p = checkPoint(pose.position)
  local yaw = pose.yaw or 0
  assert(finite(yaw), "expected finite directional sprite yaw")
  local camera = self.camera
  local azimuth, elevation = camera.viewAzimuth, camera.viewElevation
  if camera.perspective then
    local x, y, z = camera.eye.x - p.x, camera.eye.y - p.y, camera.eye.z - p.z
    local horizontal = math.sqrt(x * x + z * z)
    if horizontal > 0 then
      azimuth = atan2(x, z)
    end
    if horizontal > 0 or y ~= 0 then
      elevation = atan2(y, horizontal)
    end
  end
  local band = asset.bands[1]
  for i = 2, #asset.bands do
    local nextBand = asset.bands[i]
    if elevation <= (band.elevation + nextBand.elevation) / 2 then
      break
    end
    band = nextBand
  end
  -- Columns step the viewer from the front around to the character's right,
  -- which faces local -X when the character faces +Z.
  local column = math.floor((yaw - azimuth) * band.count / (2 * math.pi) + 0.5) % band.count + 1
  local turn
  if band.rotate then
    local x, z = math.sin(yaw), math.cos(yaw)
    local up = style.facing == "upright" and 0 or x * camera.up.x + z * camera.up.z
    local right = x * camera.right.x + z * camera.right.z
    if math.abs(right) + math.abs(up) > 1e-10 then
      turn = atan2(right, up)
    end
  end
  submitBillboard(self, asset.image, p, style, band.cells[column], turn)
end

---@param image Image
---@param layout SceneStackLayout
---@return SceneStackAsset
local function spriteStack(image, layout)
  local columns, rows, slices = layout.columns, layout.rows, layout.slices
  assert(positiveInteger(columns) and positiveInteger(rows), "expected positive integer stack grid")
  assert(
    positiveInteger(slices) and slices <= columns * rows,
    "slice count exceeds grid or is not a positive integer"
  )
  assert(layout.order == nil or layout.order == "bottomToTop", "expected bottomToTop slice order")
  local width, height = image:getPixelDimensions()
  assert(width % columns == 0 and height % rows == 0, "stack grid must divide the image dimensions")
  return setmetatable({
    image = image,
    columns = columns,
    rows = rows,
    slices = slices,
    spanU = 1 / columns - 1 / width,
    spanV = 1 / rows - 1 / height,
  }, StackAsset)
end

-- Bake unit-sized quads once. Each placement supplies its dimensions and yaw to the shader.
function StackAsset:getMesh()
  if self.mesh then
    return self.mesh
  end
  local vertices, indices = {}, {}
  local imageWidth, imageHeight = self.image:getPixelDimensions()
  for i = 0, self.slices - 1 do
    local level = self.slices == 1 and 0 or i / (self.slices - 1)
    local column, row = i % self.columns, math.floor(i / self.columns)
    local base = #vertices
    for _, uv in ipairs(spriteUV) do
      -- Inset by half a texel to keep neighboring atlas cells out of bilinear samples.
      local u = (column + uv[1]) / self.columns + (0.5 - uv[1]) / imageWidth
      local v = (row + uv[2]) / self.rows + (0.5 - uv[2]) / imageHeight
      vertices[#vertices + 1] = { uv[1] - 0.5, level, 0.5 - uv[2], u, v }
    end
    for _, index in ipairs({ 1, 2, 3, 3, 2, 4 }) do
      indices[#indices + 1] = base + index
    end
  end
  local mesh = love.graphics.newMesh(spriteFormat, vertices, "triangles", "static")
  mesh:setVertexMap(indices)
  mesh:setTexture(self.image)
  self.mesh = mesh
  return mesh
end

function Frame:stack(asset, pose, size)
  assert(self.items, "stack submissions belong to the current draw callback")
  assert(getmetatable(asset) == StackAsset, "expected a Scene3D sprite stack asset")
  local p = checkPoint(pose.position)
  local yaw = pose.yaw or 0
  assert(finite(yaw), "expected finite stack yaw")
  assert(
    finite(size.width)
      and size.width > 0
      and finite(size.height)
      and size.height > 0
      and finite(size.depth)
      and size.depth > 0,
    "stack dimensions must be positive"
  )
  local c, s = math.cos(yaw), math.sin(yaw)
  local item = {
    stack = asset,
    origin = { p.x, p.y, p.z, size.height },
    basis = { size.width * c, -size.width * s, size.depth * s, size.depth * c },
  }
  if size.material ~= nil then
    applyMaterial(item, size.material, "stack")
    item.outlineUV =
      { item.outlineWidth / size.width, item.outlineWidth / size.depth, asset.spanU, asset.spanV }
  end
  self.items[#self.items + 1] = item
end

local MeshAsset = {}
MeshAsset.__index = MeshAsset
local meshFormat = {
  { "VertexPosition", "float", 3 },
  { "VertexTexCoord", "float", 2 },
  { "VertexNormal", "float", 3 },
}
local unitScale = point(1, 1, 1)
local identityBasis = { x = point(1, 0, 0), y = point(0, 1, 0), z = point(0, 0, 1) }

---@param image Image|Canvas base-color texture
---@param vertices SceneMeshVertex[]
---@param indices number[] one-based triangle indices
---@return SceneMeshAsset
---@param opaque? boolean ignore texture alpha for an opaque material
---@param dynamic? boolean allow repeated pose uploads for a skinned mesh
local function indexedMesh(image, vertices, indices, opaque, dynamic)
  assert(image and (image:typeOf("Image") or image:typeOf("Canvas")), "indexedMesh expects an Image or Canvas")
  assert(type(vertices) == "table" and #vertices >= 3, "indexedMesh needs at least three vertices")
  assert(
    type(indices) == "table" and #indices >= 3 and #indices % 3 == 0,
    "expected triangle indices"
  )
  local rows, extent = {}, point(0, 0, 0)
  for i = 1, #vertices do
    local v = vertices[i]
    local p = checkPoint(v.position)
    local n = unit(checkPoint(v.normal))
    assert(finite(v.u) and finite(v.v), "mesh UVs must be finite")
    rows[i] = { p.x, p.y, p.z, v.u, v.v, n.x, n.y, n.z }
    for _, axis in ipairs(axes) do
      extent[axis] = math.max(extent[axis], math.abs(p[axis]))
    end
  end
  for i = 1, #indices do
    assert(positiveInteger(indices[i]) and indices[i] <= #rows, "mesh index outside vertex array")
  end
  local buffer =
    love.graphics.newMesh(meshFormat, rows, "triangles", dynamic and "dynamic" or "static")
  local ok, message = pcall(function()
    buffer:setVertexMap(indices)
    buffer:setTexture(image)
  end)
  if not ok then
    buffer:release()
    error(message, 0)
  end
  return setmetatable({
    buffer = buffer,
    extent = extent,
    opaque = opaque == true,
    bindRows = dynamic and rows or nil,
  }, MeshAsset)
end

-- Take ownership of an already uploaded LÖVE triangle mesh. Extent is measured
-- about its authored origin, not the center of its bounding box.
---@param buffer Mesh
---@param extent ScenePoint
---@return SceneMeshAsset
local function adoptMesh(buffer, extent)
  assert(buffer and buffer:typeOf("Mesh") and buffer:getDrawMode() == "triangles",
    "adoptMesh expects a triangle Mesh")
  local expected = { VertexPosition = 3, VertexTexCoord = 2, VertexNormal = 3 }
  for _, attribute in ipairs(buffer:getVertexFormat()) do
    if attribute[2] == "float" and expected[attribute[1]] == attribute[3] then
      expected[attribute[1]] = nil
    end
  end
  assert(not next(expected), "adoptMesh needs float position, UV and normal attributes")
  local e = checkPoint(extent)
  assert(e.x >= 0 and e.y >= 0 and e.z >= 0, "mesh extent must be nonnegative")
  return setmetatable({ buffer = buffer, extent = copyPoint(e), opaque = false }, MeshAsset)
end

---@param field SceneHeightfield
---@param style SceneGroundStyle
---@return SceneMeshAsset
local function groundMesh(field, style)
  assert(love and love.graphics and love.image, "groundMesh needs love.graphics and love.image")
  local built = terrain.ground(field, style)
  local data = love.image.newImageData(built.width, built.height)
  for index, color in ipairs(built.colors) do
    local texel = index - 1
    data:setPixel(
      texel % built.width,
      math.floor(texel / built.width),
      color[1],
      color[2],
      color[3],
      1
    )
  end
  local palette = love.graphics.newImage(data)
  palette:setFilter("nearest", "nearest")
  data:release()
  local buffer = love.graphics.newMesh(meshFormat, built.rows, "triangles", "static")
  buffer:setTexture(palette)
  local asset = setmetatable({
    buffer = buffer,
    extent = built.extent,
    opaque = true,
    palette = palette,
  }, MeshAsset)
  -- Paint drawn by pixel: a cutout layer over the ground, which a model
  -- draws as one more part.
  if built.overlay then
    local paint = love.graphics.newImage(built.paint)
    paint:setFilter("nearest", "nearest")
    local layer = love.graphics.newMesh(meshFormat, built.overlay, "triangles", "static")
    layer:setTexture(paint)
    local e = built.extent
    asset.overlay = setmetatable({
      buffer = layer,
      extent = { x = e.x, y = e.y + 0.02, z = e.z },
      opaque = false,
      palette = paint,
    }, MeshAsset)
    if built.ownsPaint then
      built.paint:release()
    end
  end
  return asset
end

---@param spec SceneFoliageSpec
---@return SceneFoliageMaterial
local function foliageMaterial(spec)
  return require("tuascene3d_foliage").material(spec)
end

function MeshAsset:release()
  if self.buffer then
    self.buffer:release()
    self.buffer, self.bindRows, self.uploaded = nil, nil, nil
  end
  -- A ground mesh owns the palette it made, and its paint layer; other
  -- meshes borrow their image.
  if self.palette then
    self.palette:release()
    self.palette = nil
  end
  if self.overlay then
    self.overlay:release()
    self.overlay = nil
  end
end

---@param spec SceneWaterSpec
---@return SceneWaterSurface
local function waterSurface(spec)
  return require("tuascene3d_water").create(spec, indexedMesh)
end

function Frame:water(surface, daylight)
  surface:_draw(self, daylight)
end

-- Water with a moving shore draws after the opaque layers so that it can
-- read their depth.
function Frame:_shore(surface)
  local item = table.remove(self.items)
  item.shore = surface
  self.waters[#self.waters + 1] = item
end

-- World directions are normalized. A zero uniform selects the per-pixel view direction.
local cameraLight = point(0, 0, 0)

function Frame:mesh(asset, pose, material)
  self:_modelMesh(asset, pose)
  if material then
    local item = self.items[#self.items]
    item.ramp = material.ramp
    assert(item.ramp and item.ramp:typeOf("Image"), "mesh ramp requires an Image")
    item.lightDirection = material.lightDirection == "camera" and cameraLight or unit(checkPoint(material.lightDirection))
    self.usesRamp = true
  end
end

function Frame:foliage(asset, pose, material, seconds)
  assert(seconds == nil or finite(seconds), "foliage time must be finite")
  local extension = require("tuascene3d_foliage")
  extension.check(material)
  self:_modelMesh(asset, pose)
  local item = self.items[#self.items]
  item.foliage, item.seconds = material, seconds or 0
  self.foliageExtension = extension
  if not self.camera.perspective then
    local e, s = asset.extent, pose.scale or unitScale
    local scale = math.max(s.x, s.y, s.z)
    local radius = math.sqrt(e.x*e.x + e.y*e.y + e.z*e.z)
    local padding = math.abs(material.offset)
    local bound = radius
    if material.facing == 1 then bound = radius + material.size + padding end
    if material.facing == 2 then
      -- The normal offset for an object-facing crown is in world units.
      bound = (radius + padding / scale) * material.size
    end
    local distance = dot(offset(pose.position, self.camera.eye, -1), self.camera.forward)
    item.far = math.max(item.far, distance + bound * scale + material.strength * .5 + 1)
  end
end

function Frame:_modelMesh(asset, pose, matrix, deformation)
  assert(self.items, "mesh submissions belong to the current draw callback")
  assert(getmetatable(asset) == MeshAsset and asset.buffer, "expected a live Scene3D mesh asset")
  local origin = checkPoint(pose.position)
  local scale = scaledSize(pose, unitScale, "mesh")
  local basis = placementBasis(pose, "mesh") or identityBasis
  local item =
    { mesh = asset, color = asset.color, rows = deformation and deformation.rows or asset.bindRows }
  for i, axis in ipairs(axes) do
    local a, b, c = basis.x[axis] * scale.x, basis.y[axis] * scale.y, basis.z[axis] * scale.z
    if matrix then
      item[i] = {
        a * matrix[1] + b * matrix[2] + c * matrix[3],
        a * matrix[5] + b * matrix[6] + c * matrix[7],
        a * matrix[9] + b * matrix[10] + c * matrix[11],
        a * matrix[13] + b * matrix[14] + c * matrix[15] + origin[axis],
      }
    else
      item[i] = { a, b, c, origin[axis] }
    end
  end
  if not self.camera.perspective then
    local f = self.camera.forward
    local bound = deformation and deformation.extent or asset.extent
    local far = -dot(self.camera.eye, f) + 1
    for j = 1, 4 do
      local projection = f.x * item[1][j] + f.y * item[2][j] + f.z * item[3][j]
      far = far + (j == 4 and projection or math.abs(projection) * bound[axes[j]])
    end
    item.far = far
  end
  self.items[#self.items + 1] = item
end

-- Only join consecutive submissions with identical draw state. Reordering runs
-- would change which cutout wins at equal depth.
local function sameBillboardState(a, b)
  if b.lines or b.batch or b.stack or b.mesh or a.image ~= b.image then
    return false
  end
  if
    (a.outlineWidth or 0) ~= (b.outlineWidth or 0)
    or (a.ditherLevels or 0) ~= (b.ditherLevels or 0)
  then
    return false
  end
  if a.outlineWidth and a.outlineWidth > 0 then
    return a.outlineUV[1] == b.outlineUV[1]
      and a.outlineUV[2] == b.outlineUV[2]
      and a.outlineUV[3] == b.outlineUV[3]
      and a.outlineUV[4] == b.outlineUV[4]
  end
  return true
end

local billboardFormat = { spriteFormat[1], spriteFormat[2], { "BillboardLocalUV", "float", 2 } }

local BillboardBatch = {}
BillboardBatch.__index = BillboardBatch

function BillboardBatch:release()
  for _, patch in ipairs(self.patches or {}) do
    if patch.mesh then
      patch.mesh:release()
    end
  end
  self.patches = nil
end

---@param image Image cutout texture shared by the placements
---@param placements SceneBillboardPlacement[]
---@param cellSize? number optional horizontal patch size in world units
---@return SceneBillboardBatch
local function billboardBatch(image, placements, cellSize)
  assert(image and image:typeOf("Image"), "billboardBatch expects an image")
  assert(type(placements) == "table", "expected billboard placements")
  assert(cellSize == nil or finite(cellSize) and cellSize > 0, "expected positive cell size")
  local w, h = image:getDimensions()
  local patches, cells = {}, {}
  for _, placement in ipairs(placements) do
    local p, height = checkPoint(placement.position), placement.height
    assert(finite(height) and height > 0, "billboard height must be positive")
    local cx = cellSize and math.floor(p.x / cellSize) or 0
    local cz = cellSize and math.floor(p.z / cellSize) or 0
    local column = cells[cx] or {}
    cells[cx] = column
    local patch = column[cz]
    if not patch then
      patch = {
        vertices = {},
        indices = {},
        x0 = math.huge,
        y0 = math.huge,
        z0 = math.huge,
        x1 = -math.huge,
        y1 = -math.huge,
        z1 = -math.huge,
      }
      patches[#patches + 1] = patch
      column[cz] = patch
    end
    patch.maxHeight = math.max(patch.maxHeight or 0, height)
    local halfWidth = height * w / (2 * h)
    patch.x0, patch.x1 = math.min(patch.x0, p.x - halfWidth), math.max(patch.x1, p.x + halfWidth)
    patch.y0, patch.y1 = math.min(patch.y0, p.y), math.max(patch.y1, p.y + height)
    patch.z0, patch.z1 = math.min(patch.z0, p.z - halfWidth), math.max(patch.z1, p.z + halfWidth)
    local fixed = placement.yaw ~= nil
    local dx, dz = 0, 0
    if fixed then
      local c, s = angleComponents(placement.yaw, "billboard yaw")
      dx, dz = c, -s
    end
    local base = #patch.vertices
    for _, uv in ipairs(spriteUV) do
      local offset = (2 * uv[1] - 1) * halfWidth
      patch.vertices[#patch.vertices + 1] = {
        p.x + dx * offset,
        p.y,
        p.z + dz * offset,
        uv[1],
        uv[2],
        fixed and 0 or offset,
        (1 - uv[2]) * height,
      }
    end
    for _, i in ipairs({ 1, 2, 3, 3, 2, 4 }) do
      patch.indices[#patch.indices + 1] = base + i
    end
  end
  local batch = setmetatable({ patches = patches }, BillboardBatch)
  local ok, message = pcall(function()
    for _, patch in ipairs(patches) do
      patch.mesh = love.graphics.newMesh(billboardFormat, patch.vertices, "triangles", "static")
      patch.mesh:setVertexMap(patch.indices)
      patch.mesh:setTexture(image)
      patch.vertices, patch.indices = nil, nil
      patch.x, patch.y, patch.z =
        (patch.x0 + patch.x1) / 2, (patch.y0 + patch.y1) / 2, (patch.z0 + patch.z1) / 2
      patch.radius =
        math.sqrt((patch.x1 - patch.x) ^ 2 + (patch.y1 - patch.y) ^ 2 + (patch.z1 - patch.z) ^ 2)
    end
  end)
  if not ok then
    batch:release()
    error(message, 0)
  end
  return batch
end

local calmLean = { 0, 0 }

function Frame:billboardBatch(batch, maxDepth, sway)
  checkMaxDepth(maxDepth)
  assert(self.items, "billboardBatch belongs to the current draw callback")
  assert(getmetatable(batch) == BillboardBatch and batch.patches, "expected a live billboard batch")
  local lean, wave, reach = calmLean, nil, 0
  if sway then
    assert(finite(sway.x) and finite(sway.z) and finite(sway.phase)
      and finite(sway.waveX) and finite(sway.waveZ), "billboard sway needs finite lean and wave values")
    lean, wave = { sway.x, sway.z }, { sway.waveX, sway.waveZ, sway.phase }
    reach = math.sqrt(sway.x * sway.x + sway.z * sway.z)
  end
  for _, patch in ipairs(batch.patches) do
    local radius = patch.radius + reach * patch.maxHeight
    local depth = sphereDepth(self.camera, patch.x, patch.y, patch.z, radius, maxDepth)
    if depth then
      self.items[#self.items + 1] = { batch = patch, far = depth + radius + 1, lean = lean, wave = wave }
    end
  end
end

local streamFormat = {
  billboardFormat[1],
  billboardFormat[2],
  billboardFormat[3],
  { "VertexColor", "float", 4 },
}

-- One unit quad is expanded around each pair of world-space endpoints by the vertex shader.
local LineBatch = {}
LineBatch.__index = LineBatch
local lineAttributes = { { "PaintOriginOpacity", "float", 4 }, { "PaintHorizontal", "float", 3 } }

---@param style SceneLineStyle
---@return SceneLineBatch
local function lineBatch(style)
  assert(finite(style.width) and style.width > 0, "line width must be finite and positive")
  local material = {}
  applyMaterial(material, nil, "lineBatch", style.color)
  return setmetatable({
    style = { width = style.width, color = material.color, image = style.image },
    rows = {}, count = 0, capacity = 0, revision = 0,
  }, LineBatch)
end

function LineBatch:clear()
  assert(self.rows, "line batch was released")
  self.count = 0
  self.revision = self.revision + 1
end

function LineBatch:add(from, to)
  assert(self.rows, "line batch was released")
  checkPoint(from)
  checkPoint(to)
  local i = self.count + 1
  local row = self.rows[i] or {}
  row[1], row[2], row[3], row[4] = from.x, from.y, from.z, self.style.width
  row[5], row[6], row[7] = to.x, to.y, to.z
  self.rows[i], self.count = row, i
  self.revision = self.revision + 1
end

function LineBatch:release()
  if self.quad then self.quad:release() end
  if self.stream then self.stream:release() end
  self.quad, self.stream, self.rows = nil, nil, nil
end

local function drawLineBatch(batch, revision)
  assert(batch.rows and revision == batch.revision, "line batch changed after submission")
  local g = love.graphics
  if not batch.quad then
    batch.quad = g.newMesh(spriteFormat, {
      { -0.5, 0, 0, 0, 0 }, { 0.5, 0, 0, 1, 0 },
      { -0.5, 1, 0, 0, 1 }, { 0.5, 1, 0, 1, 1 },
    }, "triangles", "static")
    batch.quad:setVertexMap({ 1, 2, 3, 3, 2, 4 })
    batch.quad:setTexture(batch.style.image)
  end
  if batch.count > batch.capacity then
    local capacity = math.max(1, batch.capacity)
    while capacity < batch.count do capacity = capacity * 2 end
    local stream = g.newMesh(lineAttributes, capacity, "points", "stream")
    for _, field in ipairs(lineAttributes) do
      batch.quad:attachAttribute(field[1], stream, "perinstance")
    end
    if batch.stream then batch.stream:release() end
    batch.stream, batch.capacity = stream, capacity
  end
  if batch.uploaded ~= revision then
    batch.stream:setVertices(batch.rows, 1, batch.count)
    batch.uploaded = revision
  end
  g.drawInstanced(batch.quad, batch.count)
end

function Frame:lineBatch(batch)
  assert(self.items, "lineBatch belongs to the current draw callback")
  assert(getmetatable(batch) == LineBatch and batch.rows, "expected a live line batch")
  if batch.count == 0 then return end
  if batch.instancing == nil then
    batch.instancing = love.graphics.getSupported().instancing
  end
  if not batch.instancing then
    for i = 1, batch.count do
      local r = batch.rows[i]
      self:line3D(point(r[1], r[2], r[3]), point(r[5], r[6], r[7]), batch.style)
    end
    return
  end
  local far = 1
  if not self.camera.perspective then
    local f, eye = self.camera.forward, self.camera.eye
    local offset = batch.style.width / 2 + 1 - dot(f, eye)
    for i = 1, batch.count do
      local r = batch.rows[i]
      far = math.max(far, r[1]*f.x + r[2]*f.y + r[3]*f.z + offset,
        r[5]*f.x + r[6]*f.y + r[7]*f.z + offset)
    end
  end
  self.items[#self.items + 1] = { lines = batch, revision = batch.revision, color = batch.style.color, far = far }
end

local function billboardBuffer(world, count)
  local buffer = world.billboardBuffer
  if buffer and buffer.capacity >= count then
    return buffer
  end
  local capacity = 1
  while capacity < count do
    capacity = capacity * 2
  end
  local mesh = love.graphics.newMesh(streamFormat, capacity * 4, "triangles", "stream")
  local indices, vertices = {}, {}
  for i = 0, capacity - 1 do
    local base = i * 4
    for j, uv in ipairs(spriteUV) do
      vertices[base + j] = { 0, 0, 0, uv[1], uv[2], uv[1], uv[2], 1, 1, 1, 1 }
    end
    local k = i * 6
    indices[k + 1], indices[k + 2], indices[k + 3] = base + 1, base + 2, base + 3
    indices[k + 4], indices[k + 5], indices[k + 6] = base + 3, base + 2, base + 4
  end
  mesh:setVertexMap(indices)
  if buffer then
    buffer.mesh:release()
  end
  world.billboardBuffer = { capacity = capacity, mesh = mesh, vertices = vertices }
  return world.billboardBuffer
end

local function drawBillboards(world, items, first, last)
  local count = last - first + 1
  local buffer = billboardBuffer(world, count)
  local index = 0
  for i = first, last do
    local cell = items[i].cell
    local color = items[i].color or white
    for _, corner in ipairs(items[i].corners) do
      index = index + 1
      local v = buffer.vertices[index]
      v[1], v[2], v[3] = corner.x, corner.y, corner.z
      v[4] = cell and cell.u + v[6] * cell.spanU or v[6]
      v[5] = cell and cell.v + v[7] * cell.spanV or v[7]
      v[8], v[9], v[10] = color[1], color[2], color[3]
    end
  end
  local mesh = buffer.mesh
  mesh:setVertices(buffer.vertices, 1, index)
  mesh:setDrawRange(1, count * 6)
  mesh:setTexture(items[first].image)
  love.graphics.draw(mesh)
  mesh:setTexture()
end

local function drawSprites(world, items, shader, foliage)
  local lastLean, lastMaterial
  local first = 1
  while items and first <= #items do
    local item = items[first]
    local color = (item.lines or item.mesh or item.stack) and item.color or white
    love.graphics.setColor(color[1], color[2], color[3], item.mesh and color[4] or 1)
    shader:send("spriteStyle", { item.outlineWidth or 0, item.ditherLevels or 0 })
    if item.outlineWidth and item.outlineWidth > 0 then
      shader:send("outlineUV", item.outlineUV)
    end
    if item.lines then
      shader:send("lineBatchEnabled", true)
      drawLineBatch(item.lines, item.revision)
      shader:send("lineBatchEnabled", false)
      first = first + 1
    elseif item.batch then
      if item.lean ~= lastLean then
        shader:send("swayLean", item.lean)
        if item.wave then shader:send("swayWave", item.wave) end
        lastLean = item.lean
      end
      shader:send("batchEnabled", true)
      love.graphics.draw(item.batch.mesh)
      shader:send("batchEnabled", false)
      first = first + 1
    elseif item.mesh then
      assert(item.mesh.buffer, "submitted mesh was released before drawing")
      if item.foliage then
        shader:send("foliageEnabled", true)
        if lastMaterial ~= item.foliage then
          foliage.bind(shader, item.foliage)
          lastMaterial = item.foliage
        end
        shader:send("leafTime", item.seconds)
      end
      shader:send("meshEnabled", true)
      if item.ramp then
        shader:send("rampEnabled", true)
        shader:send("rampTexture", item.ramp)
        sendPoint(shader, "rampLight", item.lightDirection)
      end
      shader:send("meshOpaque", item.mesh.opaque)
      shader:send("meshRowX", item[1])
      shader:send("meshRowY", item[2])
      shader:send("meshRowZ", item[3])
      if item.rows and item.mesh.uploaded ~= item.rows then
        item.mesh.buffer:setVertices(item.rows)
        item.mesh.uploaded = item.rows
      end
      love.graphics.draw(item.mesh.buffer)
      if item.ramp then shader:send("rampEnabled", false) end
      if item.foliage then shader:send("foliageEnabled", false) end
      shader:send("meshEnabled", false)
      first = first + 1
    elseif item.stack then
      shader:send("stackEnabled", true)
      shader:send("stackOriginHeight", item.origin)
      shader:send("stackBasis", item.basis)
      love.graphics.draw(item.stack:getMesh())
      shader:send("stackEnabled", false)
      first = first + 1
    else
      local last = first
      while last < #items and sameBillboardState(item, items[last + 1]) do
        last = last + 1
      end
      drawBillboards(world, items, first, last)
      first = last + 1
    end
  end
end

local function bindView(shader, camera, target)
  sendPoint(shader, "eye", camera.eye)
  sendPoint(shader, "rightAxis", camera.right)
  sendPoint(shader, "upAxis", camera.up)
  sendPoint(shader, "forwardAxis", camera.forward)
  shader:send("targetCenter", {
    target:getWidth() * (0.5 + camera.offsetX / camera.width),
    target:getHeight() * (0.5 + camera.offsetY / camera.height),
  })
  local verticalScale = target:getHeight() / (2 * camera.halfHeight)
  local horizontalScale = camera.height * target:getWidth() / (2 * camera.halfHeight * camera.width)
  shader:send("pixelScale", { horizontalScale, verticalScale })
  shader:send("nearPlane", camera.near)
  shader:send("perspective", camera.perspective and 1 or 0)
end

local function bindFog(shader, fog)
  shader:send("groundFog", fog.ground)
  shader:send("inverseVisibility", fog.inverseVisibility)
  shader:send("extinction", fog.extinction)
  shader:send("fogRange", fog.range)
  shader:sendColor("fogNear", fog.near)
  shader:sendColor("fogMiddle", fog.middle)
  shader:sendColor("fogFar", fog.far)
end

local shoreDepthFormat

-- A readable depth attachment for water that reads the scene under it, or
-- nil when the target or the system cannot provide one.
local function shoreDepth(world, target, depthTarget)
  if depthTarget then
    return depthTarget:isReadable() and depthTarget or nil
  end
  if target:getMSAA() > 1 then
    return nil
  end
  if shoreDepthFormat == nil then
    shoreDepthFormat = false
    local formats = love.graphics.getCanvasFormats(true)
    for _, format in ipairs({ "depth24", "depth32f", "depth16" }) do
      if formats[format] then
        shoreDepthFormat = format
        break
      end
    end
  end
  if not shoreDepthFormat then
    return nil
  end
  local w, h = target:getDimensions()
  local depth = world.shoreDepth
  if not depth or depth:getWidth() ~= w or depth:getHeight() ~= h then
    local replacement =
      love.graphics.newCanvas(w, h, { format = shoreDepthFormat, readable = true, dpiscale = 1 })
    replacement:setFilter("nearest", "nearest")
    world.shoreDepth = replacement
    if depth then
      depth:release()
    end
  end
  return world.shoreDepth
end

-- Blend each shore surface over the finished opaque layers. The pass reads
-- their depth, then writes the surface depth back for later layers and the
-- lens.
local function drawShore(world, camera, target, waters, depth, far, fog, shader)
  local g = love.graphics
  local key = fog and "fogWaterShader" or "waterShader"
  local water = world[key]
  if not water then
    local define = "#define SCENE_WATER\n" .. (fog and "#define SCENE_FOG\n" or "")
    water = g.newShader(define .. cutoutShader, define .. vertexShader)
    world[key] = water
  end
  g.setCanvas(target)
  g.setDepthMode()
  g.setBlendMode("alpha", "alphamultiply")
  g.setShader(water)
  bindView(water, camera, target)
  water:send("orthoFar", far)
  if fog then
    bindFog(water, fog)
  end
  water:send("sceneDepth", depth)
  water:send("depthScale", {
    camera.perspective and camera.near or far,
    camera.perspective and 1 or 0,
  })
  water:send("sceneSize", { target:getWidth(), target:getHeight() })
  water:send("meshEnabled", true)
  for _, item in ipairs(waters) do
    assert(item.mesh.buffer, "submitted mesh was released before drawing")
    local color = item.color or white
    g.setColor(color[1], color[2], color[3], 1)
    item.shore:_bindShore(water)
    water:send("meshRowX", item[1])
    water:send("meshRowY", item[2])
    water:send("meshRowZ", item[3])
    g.draw(item.mesh.buffer)
  end
  -- Write the surface depth with the same waves. The depth canvas is now a
  -- target, so the pass binds the water's own texture in its place.
  g.setCanvas({ target, depthstencil = depth })
  g.setColorMask(false, false, false, false)
  g.setDepthMode("less", true)
  g.setBlendMode("replace")
  water:send("waterDepthOnly", true)
  for _, item in ipairs(waters) do
    item.shore:_bindShore(water)
    water:send("sceneDepth", item.mesh.buffer:getTexture())
    water:send("meshRowX", item[1])
    water:send("meshRowY", item[2])
    water:send("meshRowZ", item[3])
    g.draw(item.mesh.buffer)
  end
  water:send("waterDepthOnly", false)
  water:send("meshEnabled", false)
  g.setShader(shader)
  g.setColorMask(true, true, true, true)
end

local function renderSolid(world, camera, target, items, paint, preserveColor, background, depthTarget, foliage, ramp, waters)
  local g = love.graphics
  local shoreTarget = waters and #waters > 0 and shoreDepth(world, target, depthTarget) or nil
  if depthTarget or shoreTarget then
    g.setCanvas({ target, depthstencil = depthTarget or shoreTarget })
  else
    g.setCanvas({ target, depth = true })
  end
  g.origin()
  g.setScissor()
  g.setStencilTest()
  g.setColorMask(true, true, true, true)
  g.setWireframe(false)
  g.setMeshCullMode("none")
  g.setBlendMode("replace")
  g.setColor(1, 1, 1, 1)
  if preserveColor then
    g.clear(false, false, 1)
  else
    g.clear(0, 0, 0, 0, 0, 1)
  end
  g.setDepthMode("less", true)
  local fog = camera.fog
  local key = fog and "fogShader" or "shader"
  if foliage then key = fog and "fogFoliageShader" or "foliageShader" end
  if ramp then key = key .. "Ramp" end
  local shader = world[key]
  if not shader then
    local define = fog and "#define SCENE_FOG\n" or ""
    if ramp then define = define .. "#define SCENE_RAMP\n" end
    local vertex, pixel = vertexShader, cutoutShader
    if foliage then
      define = define .. "#define SCENE_FOLIAGE\n"
      vertex, pixel = foliage.vertex .. vertex, foliage.pixel .. pixel
    end
    if world.sun then
      define = define .. "#define SCENE_DAYLIGHT\n"
      pixel = world.sun:receiverSource() .. pixel
    end
    shader = g.newShader(define .. pixel, define .. vertex)
    world[key] = shader
  end
  if world.sun then
    world.sun:prepare(#world.visible > 0 and solidMesh(world) or nil)
    world.sun:bindReceiver(shader)
  end
  if ramp then shader:send("rampEnabled", false) end
  if foliage then shader:send("foliageEnabled", false) end
  if fog then bindFog(shader, fog) end
  g.setShader(shader)
  shader:send("stackEnabled", false)
  shader:send("batchEnabled", false)
  shader:send("lineBatchEnabled", false)
  shader:send("meshEnabled", false)
  bindView(shader, camera, target)
  sendPoint(shader, "uprightRight", camera.uprightRight)
  shader:send("paintEnabled", false)
  local far = 1
  if not camera.perspective then
    for _, handle in ipairs(world.visible) do
      local box = world.solids[handle.index]
      local f = camera.forward
      for _, p in ipairs(box.bounds or box.corners) do
        far = math.max(
          far,
          (p.x - camera.eye.x) * f.x + (p.y - camera.eye.y) * f.y + (p.z - camera.eye.z) * f.z + 1
        )
      end
    end
    for _, item in ipairs(items or {}) do
      if item.mesh or item.batch or item.lines then
        far = math.max(far, item.far)
      elseif item.stack then
        local p, basis, f = item.origin, item.basis, camera.forward
        local depth = (p[1] - camera.eye.x) * f.x
          + (p[2] - camera.eye.y) * f.y
          + (p[3] - camera.eye.z) * f.z
        local extent = (
          math.abs(basis[1] * f.x + basis[2] * f.z) + math.abs(basis[3] * f.x + basis[4] * f.z)
        ) / 2
        far = math.max(far, depth + extent + math.max(0, p[4] * f.y) + 1)
      else
        for _, corner in ipairs(item.corners) do
          far = math.max(far, dot(offset(corner, camera.eye, -1), camera.forward) + 1)
        end
      end
    end
    for _, item in ipairs(waters or {}) do
      far = math.max(far, item.far)
    end
  end
  for _, item in ipairs(paint or {}) do
    far = math.max(far, item.depth + item.radius + 1)
  end
  if world.fields and not camera.perspective then
    local f, eye = camera.forward, camera.eye
    for _, field in ipairs(world.fields) do
      local p = field.center
      local depth = (p[1]-eye.x)*f.x + (p[2]-eye.y)*f.y + (p[3]-eye.z)*f.z
      far = math.max(far, depth + field.radius + 1)
    end
  end
  if world.sun and not camera.perspective then far = world.sun:far(camera, far) end
  shader:send("orthoFar", far)
  if #world.visible > 0 then
    shader:send("solidGeometry", true)
    g.draw(solidMesh(world))
  end
  shader:send("solidGeometry", false)
  drawSprites(world, items, shader, foliage)
  if world.sun then world.sun:draw(camera, target, far) end
  if background then
    g.push("all")
    g.setShader()
    g.setColor(1, 1, 1, 1)
    g.setDepthMode("equal", false)
    local ok, message = pcall(background)
    g.pop()
    if not ok then error(message, 0) end
  end
  if world.fieldCount and world.fieldCount > 0 then
    require("tuascene3d_field").draw(world, camera, target, far, projectionSource, fogSource, bindView, bindFog)
    g.setShader(shader)
  end
  if waters and #waters > 0 then
    if shoreTarget then
      drawShore(world, camera, target, waters, shoreTarget, far, fog, shader)
    else
      -- Without a readable depth the surface draws as opaque.
      g.setShader(shader)
      g.setDepthMode("less", true)
      g.setBlendMode("replace")
      drawSprites(world, waters, shader, foliage)
    end
  end
  if paint and #paint > 0 then
    table.sort(paint, function(a, b)
      if a.depth == b.depth then
        return a.order < b.order
      end
      return a.depth > b.depth
    end)
    shader:send("paintEnabled", true)
    g.setDepthMode("lequal", false)
    g.setBlendMode("alpha", "alphamultiply")
    if world.canInstance == nil then
      world.canInstance = g.getSupported().instancing
    end
    local first = 1
    while first <= #paint do
      local item = paint[first]
      local last = first
      if world.canInstance and not item.transient then
        while last < #paint and paint[last + 1].art == item.art do
          last = last + 1
        end
      end
      shader:send("paintInstanced", last > first)
      if last > first then
        g.setColor(1, 1, 1, 1)
        painter.drawInstances(world, paint, first, last)
      else
        sendPoint(shader, "paintOrigin", item.position)
        sendPoint(shader, "paintRight", item.right)
        sendPoint(shader, "paintDown", item.down)
        g.setColor(1, 1, 1, item.opacity)
        if item.transient then
          painter.drawTransient(world, item.art)
        else
          item.art:draw()
        end
      end
      first = last + 1
    end
  end
  if depthTarget then return camera.perspective and camera.near or far end
end

local function drawSolid(world, camera, submit, destination, depthTarget)
  local items, paint, background, foliage, ramp, waters
  if submit or world.sun then
    items, paint, waters = {}, {}, {}
    local frame =
      setmetatable({ camera = camera, items = items, paint = paint, waters = waters }, Frame)
    if world.sun then world.sun:foliage(frame, love.timer.getTime()) end
    local ok, message = true, nil
    if world.liveParticles then require("tuascene3d_particles").draw(world, frame) end
    if submit then ok, message = pcall(submit, frame) end
    background, foliage, ramp = frame.sky, frame.foliageExtension, frame.usesRamp
    frame.items, frame.camera, frame.paint, frame.sky, frame.waters = nil, nil, nil, nil, nil
    if not ok then
      error(message, 0)
    end
  end
  if (world.fieldCount or 0) == 0 and not depthTarget and not background and not (world.sun and #world.sun.models > 0) and #world.visible == 0 and (not items or #items + #paint + #waters == 0) then
    return
  end
  local g = love.graphics
  local w, h = math.ceil(camera.width), math.ceil(camera.height)
  if destination then
    return renderSolid(world, camera, destination, items, paint, true, background, depthTarget, foliage, ramp, waters)
  end
  if camera.lensHeight or camera.tiltShift or camera.depthOfField then
    return require("tuascene3d_lens").draw(world, camera, renderSolid, items, paint, background, foliage, ramp, waters)
  end
  local target = world.target
  if not target or target:getWidth() ~= w or target:getHeight() ~= h then
    local replacement = g.newCanvas(w, h, { dpiscale = 1, msaa = world.msaa })
    if target then
      target:release()
    end
    world.target = replacement
    target = replacement
  end
  g.push("all")
  local ok, message = pcall(renderSolid, world, camera, target, items, paint, false, background, nil, foliage, ramp, waters)
  g.pop()
  if not ok then
    error(message, 0)
  end
  g.origin()
  g.setShader()
  g.setDepthMode()
  g.setWireframe(false)
  g.setColor(1, 1, 1, 1)
  g.setBlendMode("alpha", "premultiplied")
  g.draw(target, camera.x, camera.y, 0, camera.width / w, camera.height / h)
end

function World:draw(camera, mode, submit, destination, depthTarget)
  if self.sun and mode == nil then mode = "solid" end
  assert(self.solids, "Scene3D world was released")
  assert(mode == nil or mode == "wireframe" or mode == "solid", "expected wireframe or solid")
  assert(
    submit == nil or (mode == "solid" and type(submit) == "function"),
    "sprite submission requires solid mode"
  )
  if destination ~= nil then
    assert(mode == "solid" and destination:typeOf("Canvas"), "direct scene drawing requires a Canvas")
    assert(camera.x == 0 and camera.y == 0 and camera.width == destination:getWidth()
      and camera.height == destination:getHeight(), "direct scene viewport must cover the canvas")
  end
  if depthTarget then
    assert(destination and depthTarget:typeOf("Canvas"), "a depth attachment requires a scene canvas")
  end
  assert(not self.drawing, "cannot nest draws of the same world")
  love.graphics.push("all")
  self.drawing = true
  local ok, message = pcall(mode == "solid" and drawSolid or drawBoxes, self, camera, submit, destination, depthTarget)
  self.drawing = false
  love.graphics.pop()
  if not ok then
    error(message, 0)
  end
  if depthTarget then return message end
end

---@param options SceneOrthoOptions|ScenePerspectiveOptions
---@return SceneCamera
local function camera(options)
  local perspective = options.projection == "perspective"
  local halfHeight
  if perspective then
    halfHeight = perspectiveHalfHeight(options.fovY)
  else
    assert(options.projection == "orthographic", "expected perspective or orthographic projection")
    assert(finite(options.span) and options.span > 0, "camera span must be positive")
    halfHeight = options.span / 2
  end
  local view = setmetatable({
    perspective = perspective,
    halfHeight = halfHeight,
    near = perspective and 0.01 or 0,
  }, Camera)
  view:setProjectionOffset(0, 0)
  view:setViewport(0, 0, 1, 1)
  view:lookAt(point(0, 0, 0), point(0, 0, -1))
  return view
end

---@class SceneDepthPass
---@field release fun(self: SceneDepthPass) release the current depth canvas after its last use
---@field render fun(self: SceneDepthPass, drawDepth: fun(width: number, height: number)): Canvas?

local DepthPass = {}
DepthPass.__index = DepthPass

local function renderDepth(pass, drawDepth, width, height)
  local g = love.graphics
  g.setCanvas(pass.canvas)
  g.origin()
  g.setScissor()
  g.setStencilTest()
  g.setDepthMode()
  g.setColorMask(true, true, true, true)
  g.setWireframe(false)
  g.setMeshCullMode("none")
  g.setShader()
  g.setBlendMode("replace")
  g.setColor(1, 1, 1, 1)
  g.clear(3.4028234e38, 0, 0, 1)
  drawDepth(width, height)
end

function DepthPass:release()
  assert(not self.drawing, "cannot release a depth pass during its draw")
  if self.canvas then
    self.canvas:release()
    self.canvas = nil
  end
  self.released = true
end

function DepthPass:render(drawDepth)
  assert(not self.released, "Scene3D depth pass was released")
  assert(type(drawDepth) == "function", "expected a room depth drawing callback")
  assert(not self.drawing, "depth pass is already drawing")
  local g = love.graphics
  if self.supported == nil then
    self.supported = g.getCanvasFormats().r32f == true
  end
  if not self.supported then
    return nil
  end
  local target = g.getCanvas()
  local w, h = g.getDimensions()
  local dpi = g.getDPIScale()
  if target then
    w, h = target:getDimensions()
    dpi = target:getDPIScale()
  end
  if self.width ~= w or self.height ~= h or self.dpi ~= dpi then
    local canvas = g.newCanvas(w, h, { format = "r32f", dpiscale = dpi })
    canvas:setFilter("nearest", "nearest")
    self.canvas = canvas
    self.width, self.height, self.dpi = w, h, dpi
  end
  g.push("all")
  self.drawing = true
  local ok, message = pcall(renderDepth, self, drawDepth, w, h)
  self.drawing = false
  g.pop()
  if not ok then
    error(message, 0)
  end
  return self.canvas
end

---@return SceneDepthPass
local function depthPass()
  return setmetatable({}, DepthPass)
end

---@class SceneEffectStack
---@field release fun(self: SceneEffectStack) release owned buffers after the last draw
---@field draw fun(self: SceneEffectStack, drawWorld: fun())

local Effects = {}
Effects.__index = Effects

local function composite(g, source, shader)
  g.origin()
  g.setColor(1, 1, 1, 1)
  g.setBlendMode("alpha", "premultiplied")
  g.setShader(shader)
  g.draw(source)
end

local function releaseBuffers(buffers)
  for _, buffer in ipairs(buffers) do
    buffer:release()
  end
end

function Effects:release()
  assert(not self.drawing, "cannot release an effect stack during its draw")
  if self.buffers then
    releaseBuffers(self.buffers)
    self.buffers = nil
  end
  self.shaders = nil
end

local function captureEffects(stack, drawWorld)
  local g = love.graphics
  local target = g.getCanvas()
  local w, h = g.getDimensions()
  local dpi = g.getDPIScale()
  if target then
    w, h = target:getDimensions()
    dpi = target:getDPIScale()
  end
  if stack.width ~= w or stack.height ~= h or stack.dpi ~= dpi then
    local buffers = {}
    for i = 1, math.min(2, #stack.shaders) do
      local ok, canvas = pcall(g.newCanvas, w, h, { dpiscale = dpi })
      if not ok then
        releaseBuffers(buffers)
        error(canvas, 0)
      end
      buffers[i] = canvas
    end
    if stack.buffers then
      releaseBuffers(stack.buffers)
    end
    stack.buffers = buffers
    stack.width, stack.height, stack.dpi = w, h, dpi
  end
  local buffers = stack.buffers
  g.setCanvas(buffers[1])
  g.clear(0, 0, 0, 0)
  drawWorld()
  g.setScissor()
  g.setStencilTest()
  g.setDepthMode()
  g.setColorMask(true, true, true, true)
  g.setWireframe(false)
  for i = 1, #stack.shaders - 1 do
    g.setCanvas(buffers[i % 2 + 1])
    g.clear(0, 0, 0, 0)
    composite(g, buffers[(i - 1) % 2 + 1], stack.shaders[i])
  end
  return buffers[(#stack.shaders - 1) % 2 + 1]
end

function Effects:draw(drawWorld)
  assert(self.shaders, "Scene3D effect stack was released")
  assert(not self.drawing, "cannot nest the same effect stack")
  local g = love.graphics
  g.push("all")
  self.drawing = true
  local ok, result = pcall(captureEffects, self, drawWorld)
  self.drawing = false
  g.pop()
  if not ok then
    error(result, 0)
  end
  g.push("all")
  local drawn, message = pcall(composite, g, result, self.shaders[#self.shaders])
  g.pop()
  if not drawn then
    error(message, 0)
  end
end

---@param shaders Shader[] shaders in application order
---@return SceneEffectStack
local function effectStack(shaders)
  assert(type(shaders) == "table" and #shaders > 0, "effectStack needs an ordered list of shaders")
  local passes = {}
  for i, shader in ipairs(shaders) do
    assert(shader:typeOf("Shader"), "effectStack expects LÖVE shaders")
    passes[i] = shader
  end
  return setmetatable({ shaders = passes }, Effects)
end

---@class SceneSegmentHit
---@field id number caller's collider ID
---@field fraction number first contact on the closed segment, from zero to one
---@field point ScenePoint world-space contact

---@class SceneColliders
---@field setCapsule fun(self: SceneColliders, id: number, feet: ScenePoint, radius: number, height: number)
---@field setCylinder fun(self: SceneColliders, id: number, base: ScenePoint, radius: number, height: number)
---@field remove fun(self: SceneColliders, id: number)
---@field castSphere fun(self: SceneColliders, start: ScenePoint, finish: ScenePoint, radius: number): SceneSegmentHit?
---@field castSegment fun(self: SceneColliders, start: ScenePoint, finish: ScenePoint): SceneSegmentHit?

local Colliders = {}
Colliders.__index = Colliders
local cellSize = 2

local function unlink(space, body)
  local column = space.cells[body.cx]
  local cell = column[body.cz]
  cell[body.id] = nil
  if not next(cell) then
    column[body.cz] = nil
    if not next(column) then
      space.cells[body.cx] = nil
    end
  end
end

local function setIndexedBody(self, id, base, radius, height, capsule)
  assert(finite(id) and id > 0 and id == math.floor(id), "expected a positive integer collider ID")
  checkPoint(base)
  assert(
    finite(radius) and radius > 0 and finite(height) and height > 0,
    "expected positive collider dimensions"
  )
  assert(not capsule or height >= 2 * radius, "capsule height must span its positive diameter")
  local cx, cz = math.floor(base.x / cellSize), math.floor(base.z / cellSize)
  local body = self.bodies[id]
  if not body then
    body = { id = id }
    self.bodies[id] = body
    self.count = self.count + 1
  end
  if body.cx ~= cx or body.cz ~= cz then
    if body.cx then
      unlink(self, body)
    end
    local column = self.cells[cx] or {}
    self.cells[cx] = column
    local cell = column[cz] or {}
    column[cz] = cell
    cell[id] = body
    body.cx, body.cz = cx, cz
  end
  body.capsule = capsule
  body.x, body.y, body.z = base.x, base.y, base.z
  if body.radius == self.maxRadius and radius < body.radius then
    self.radiusDirty = true
  end
  body.radius, body.top = radius, base.y + height
  self.maxRadius = math.max(self.maxRadius, radius)
end

function Colliders:setCylinder(id, base, radius, height)
  setIndexedBody(self, id, base, radius, height, false)
end

function Colliders:setCapsule(id, feet, radius, height)
  setIndexedBody(self, id, feet, radius, height, true)
end

function Colliders:remove(id)
  local body = self.bodies[id]
  if body then
    unlink(self, body)
    self.bodies[id] = nil
    self.count = self.count - 1
    if body.radius == self.maxRadius then
      self.radiusDirty = true
    end
  end
end

local function cylinderFraction(body, start, dx, dy, dz, limit, padding)
  local enter, leave = 0, limit
  local bottom, top = body.y - padding, body.top + padding
  if dy == 0 then
    if start.y < bottom or start.y > top then
      return nil
    end
  else
    local low, high = (bottom - start.y) / dy, (top - start.y) / dy
    enter = math.max(enter, math.min(low, high))
    leave = math.min(leave, math.max(low, high))
    if enter > leave then
      return nil
    end
  end
  local x, z = start.x - body.x, start.z - body.z
  local a = dx * dx + dz * dz
  local r2 = (body.radius + padding) ^ 2
  if a == 0 then
    if x * x + z * z <= r2 then
      return enter, leave
    end
    return nil
  end
  local cross = x * dz - z * dx
  local disc = a * r2 - cross * cross
  if disc < 0 then
    return nil
  end
  local mid = -(x * dx + z * dz)
  local root = math.sqrt(disc)
  enter = math.max(enter, (mid - root) / a)
  leave = math.min(leave, (mid + root) / a)
  if enter <= leave then
    return enter, leave
  end
end

-- Squared distance to the finite cylinder is convex along the segment. Its
-- derivative brackets the minimum even when first contact is on the circular rim.
local function cylinderDistance(body, start, dx, dy, dz, t)
  local x, z = start.x - body.x + dx * t, start.z - body.z + dz * t
  local radial = math.sqrt(x * x + z * z)
  local gap = math.max(0, radial - body.radius)
  local y = start.y + dy * t
  local vertical = y - math.max(body.y, math.min(body.top, y))
  local rate = vertical * dy
  if gap > 0 then
    rate = rate + (gap / radial) * (x * dx + z * dz)
  end
  return gap * gap + vertical * vertical, rate
end

local function sphereCylinderFraction(body, start, dx, dy, dz, limit, radius)
  local enter, leave = cylinderFraction(body, start, dx, dy, dz, limit, radius)
  if not enter then
    return
  end
  local r2 = radius * radius
  local tolerance = r2 * 1e-12
  local distance, rate = cylinderDistance(body, start, dx, dy, dz, enter)
  if distance <= r2 + tolerance then
    return enter
  end
  if rate >= 0 then
    return
  end
  local lo, hi = enter, leave
  for _ = 1, 52 do
    local mid = (lo + hi) / 2
    distance, rate = cylinderDistance(body, start, dx, dy, dz, mid)
    if rate < 0 then
      lo = mid
    else
      hi = mid
    end
  end
  distance = cylinderDistance(body, start, dx, dy, dz, hi)
  if distance > r2 + tolerance then
    return
  end
  if distance >= r2 then
    return hi
  end
  lo = enter
  for _ = 1, 52 do
    local mid = (lo + hi) / 2
    if cylinderDistance(body, start, dx, dy, dz, mid) <= r2 then
      hi = mid
    else
      lo = mid
    end
  end
  return hi
end

local function visitIndexed(bodies, start, dx, dy, dz, radius, fraction, id)
  for key, body in pairs(bodies) do
    local t
    if body.capsule then
      t = capsuleQueries.entry(
        start.x - body.x,
        start.y,
        start.z - body.z,
        body.y + body.radius,
        body.top - body.radius,
        body.radius + radius,
        dx,
        dy,
        dz,
        fraction
      )
    elseif radius > 0 then
      t = sphereCylinderFraction(body, start, dx, dy, dz, fraction, radius)
    else
      t = cylinderFraction(body, start, dx, dy, dz, fraction, 0)
    end
    if t and (not id or t < fraction or (t == fraction and key < id)) then
      fraction, id = t, key
    end
  end
  return fraction, id
end

local function castIndexed(self, start, finish, radius)
  checkPoint(start)
  checkPoint(finish)
  local dx, dy, dz = finish.x - start.x, finish.y - start.y, finish.z - start.z
  local fraction, id = 1, nil
  if self.radiusDirty then
    self.maxRadius = 0
    for _, body in pairs(self.bodies) do
      self.maxRadius = math.max(self.maxRadius, body.radius)
    end
    self.radiusDirty = false
  end
  local r = self.maxRadius + radius
  local x0 = math.floor((math.min(start.x, finish.x) - r) / cellSize)
  local x1 = math.floor((math.max(start.x, finish.x) + r) / cellSize)
  local z0 = math.floor((math.min(start.z, finish.z) - r) / cellSize)
  local z1 = math.floor((math.max(start.z, finish.z) + r) / cellSize)
  -- Long sweeps and very large coordinates are cheaper and safer to scan directly.
  if
    (x1 - x0 + 1) * (z1 - z0 + 1) > self.count
    or math.max(math.abs(x0), math.abs(x1), math.abs(z0), math.abs(z1)) >= 2 ^ 52
  then
    fraction, id = visitIndexed(self.bodies, start, dx, dy, dz, radius, fraction, id)
  else
    local stepX, stepZ = 1, 1
    if dx < 0 then
      x0, x1, stepX = x1, x0, -1
    end
    if dz < 0 then
      z0, z1, stepZ = z1, z0, -1
    end
    for x = x0, x1, stepX do
      local column = self.cells[x]
      if column then
        for z = z0, z1, stepZ do
          if
            id
            and (
              (dz > 0 and z * cellSize > start.z + dz * fraction + r)
              or (dz < 0 and (z + 1) * cellSize < start.z + dz * fraction - r)
            )
          then
            break
          end
          if column[z] then
            fraction, id = visitIndexed(column[z], start, dx, dy, dz, radius, fraction, id)
          end
        end
      end
    end
  end
  if id then
    return {
      id = id,
      fraction = fraction,
      point = point(start.x + fraction * dx, start.y + fraction * dy, start.z + fraction * dz),
    }
  end
end

function Colliders:castSegment(start, finish)
  return castIndexed(self, start, finish, 0)
end

function Colliders:castSphere(start, finish, radius)
  assert(finite(radius) and radius > 0, "swept sphere radius must be finite and positive")
  return castIndexed(self, start, finish, radius)
end

---@return SceneColliders
local function colliders()
  return setmetatable({ bodies = {}, cells = {}, count = 0, maxRadius = 0 }, Colliders)
end

function World:addParticleField(spec)
  assert(self.solids and not self.drawing, "particle field requires an available world")
  return require("tuascene3d_field").new(self, spec)
end

function World:emit(effect, position, normal)
  assert(self.solids and self.sun and not self.drawing, "emit requires an available daylight world")
  return require("tuascene3d_particles").emit(self, effect, position, normal)
end

function World:startEmitter(effect, options)
  assert(self.solids and self.sun and not self.drawing, "startEmitter requires an available daylight world")
  return require("tuascene3d_particles").start(self, effect, options)
end

function World:updateParticles(dt)
  assert(self.solids and not self.drawing, "world is unavailable")
  assert(finite(dt) and dt >= 0, "particle dt must be finite and nonnegative")
  if self.fields then
    for _, field in ipairs(self.fields) do
      field.time = (field.time + dt % field.lifetime) % field.lifetime
    end
  end
  if self.liveParticles and (#self.liveParticles > 0 or (self.emitters and #self.emitters > 0)) then
    require("tuascene3d_particles").update(self, dt)
  end
end

function World:setPointLights(lights)
  assert(self.sun, "point lights require a daylight world")
  self.sun:setPointLights(lights)
end

function World:addModel(asset, pose, overrides)
  assert(self.sun, "addModel requires a daylight world")
  return self.sun:add(asset, pose, overrides)
end

---@overload fun(): SceneWorld
---@param options SceneWorldOptions
---@return SceneWorld
local function world(options)
  local result = setmetatable({ solids = {}, visible = {} }, World)
  result.particleLimit = options and options.particleLimit or 256
  assert(finite(result.particleLimit) and result.particleLimit >= 0
    and result.particleLimit == math.floor(result.particleLimit), "expected a nonnegative integer particleLimit")
  result.msaa = options and options.msaa or 0
  assert(result.msaa == 0 or result.msaa == 2 or result.msaa == 4 or result.msaa == 8,
    "expected Scene3D msaa of 0, 2, 4, or 8")
  if options and options.lighting then
    assert(options.lighting == "daylight", "unknown Scene3D lighting mode")
    require("tuascene3d_daylight").attach(result, options.shadowResolution, fogSource, bindFog)
  end
  return result
end

return {
  heightfield = heightfield,
  heightmap = heightmap,
  groundMesh = groundMesh,
  world = world,
  camera = camera,
  indexedMesh = indexedMesh,
  adoptMesh = adoptMesh,
  foliageMaterial = foliageMaterial,
  waterSurface = waterSurface,
  billboardBatch = billboardBatch,
  lineBatch = lineBatch,
  _meshFormat = meshFormat,
  _fitModelBox = fitModelBox,
  spriteStack = spriteStack,
  directionalSprite = directionalSprite,
  billboardArt = billboardArt,
  depthPass = depthPass,
  effectStack = effectStack,
  colliders = colliders,
}
