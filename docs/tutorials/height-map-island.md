---
icon: lucide/mountain
---

# Build a walkable island from a height map

Paint an island's shape as a grayscale image, place its trees and rocks in
LDtk, and walk on it in Scene3D. The finished island has a sea that washes up
its beaches, a hiker with a follow camera, large square pixels and a tilt-shift
blur that makes the island look like a small model. A tree moved in LDtk moves
in the running game.

![A hiker stands on a grassy hill above the sea, drawn in large pixels, with the top and bottom of the view blurred](../assets/tutorials/height-map-island/pixel-look.png)

The [island example](https://github.com/Kyonru/tua/tree/main/examples/3d/scene3d-island)
builds on the same pieces with a cabin, a dock, a boat and sea glass to collect.

## Before you start

Install [LÖVE 11.5](https://love2d.org/) and build the Tua CLI from source, as
in the [courtyard tutorial's setup](courtyard-3d/index.md#set-up-the-project).
Scene3D is experimental, and `tua level new` arrived after Tua 1.0.0. Step 5
uses [LDtk](https://ldtk.io) 1.5.3 or newer to move a tree.

The commands use a POSIX shell. Every step ends with a project you can build
and run.

## 1. Start the project

Create a project and a level with a terrain:

```sh
mkdir my-island
cd my-island
tua init
tua level new island --terrain
```

`tua init` creates `tua.toml`, `src/main.tua` and a `.gitignore`.
`tua level new` adds four files and the `island` level pipeline:

| File | What it holds |
| --- | --- |
| `maps/island-height.png` | The island's shape: a 33 × 33 16-bit grayscale image. Black is −2 and white is 8 world units high. |
| `maps/island.ldtk` | An LDtk project with a Start, four Trees and two Rocks already placed. Trees and Rocks have a `Size`; the Start has a `Heading`. An empty Terrain layer waits for terraces, and an empty Ground layer for paths. |
| `maps/island-path.png` | The tiles LDtk lays where you paint a path on the Ground layer. |
| `maps/island.json` | The level's manifest: the height range, the ground colors, the water level, the terraces, and which LDtk objects become which placements. |

Turn on Scene3D at the end of `tua.toml`:

```toml title="tua.toml"
[scene3d]
enabled = true
```

Then bake the level:

```sh
tua build
```

The build writes `src/generated/island/`. Its `level.tua` module holds the
placements and ground colors, beside a copy of the height image. It also
draws `preview.png`, a top-down view of the island that LDtk shows behind the
objects. `level-info.txt` summarizes what was baked. The folder is listed in
`.gitignore`, because every build makes it again.

## 2. Draw the ground and the sea

Create `src/island.tua`:

```tua title="src/island.tua"
local level = require("generated.island.level")

local function create()
  local world = Scene3D.world({ lighting = "daylight" })
  world.sun:setDirection({ x = 0.6, y = -0.65, z = 0.35 })
  local ground = Scene3D.heightmap(level.heightMap.image, {
    low = level.heightMap.low,
    high = level.heightMap.high,
  })
  local groundModel: SceneModelAsset = {
    parts = {
      {
        mesh = Scene3D.groundMesh(ground, level.ground),
      },
    },
  }
  world:addModel(groundModel, {
    position = { x = 0, y = 0, z = 0 },
  })
  world:addTerrain(ground, nil, {
    visible = false,
    layer = "ground",
  })
  local sea = Scene3D.waterSurface({
    center = { x = 0, y = level.water, z = 0 },
    size = { x = 80, z = 80 },
    terrain = ground,
    shore = {
      rise = 0.12,
      period = 5,
    },
  })
  return {
    world = world,
    ground = ground,
    sea = sea,
  }
end

return {
  create = create,
}
```

Replace `src/main.tua`:

```tua title="src/main.tua"
local Island = require("island")
local island = Island.create()
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(32) })
camera:lookAt({ x = 0, y = 30, z = 34 }, { x = 0, y = 0, z = 0 })

function love.update(dt: number)
  island.sea:update(dt, { x = 0.8, z = 0.3 })
end

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera:setViewport(0, 0, width, height)
  island.world:draw(camera, "solid", function(frame: SceneFrame)
    frame:water(island.sea)
  end)
end

function love.quit()
  island.sea:release()
  island.world:release()
end
```

`Scene3D.heightmap` reads the height image. Each pixel is a corner of the
ground grid, one unit from the next, and the map is centered on the origin.
`Scene3D.groundMesh` draws the ground as flat-colored facets. The colors come
from the manifest's bands: wet sand at the waterline, then dry sand, then grass
that turns to rock on steep faces. The same heights go into the world a second
time with `world:addTerrain`, hidden, so that the hiker in step 4 can stand on
them.

The sea is a water surface at the level's water height. Because it knows the
ground under it, it is light where the water is shallow, rings the beach with
foam and washes up the shore every five seconds. `sea:update` moves its waves
along the wind.

Build and run it:

```sh
tua build
love build
```

![A sandy island with a grassy hill and a rocky top, ringed with foam in a blue sea](../assets/tutorials/height-map-island/ground-and-sea.png)

Close the window to stop the game.

## 3. Plant trees and rocks

The trees and rocks are built from flat-colored triangles. Save
[`lowpoly.tua`](https://github.com/Kyonru/tua/blob/main/examples/3d/scene3d-island/src/lowpoly.tua)
from the island example as `src/lowpoly.tua`. It builds a mesh from cones,
boxes and lumpy blobs, and colors each triangle from a palette image with one
pixel per color.

Replace `src/island.tua`:

```tua title="src/island.tua"
local level = require("generated.island.level")
local lowpoly = require("lowpoly")

local point = lowpoly.point

-- Swatches in the palette image, in the order of COLORS.
local TRUNK = 1
local PINE = 2
local ROCK = 3
local COLORS = {
  { 0.45, 0.31, 0.22 },
  { 0.24, 0.5, 0.34 },
  { 0.62, 0.6, 0.62 },
}

-- The Size set on an object in LDtk, or a default.
local function size(placement: level.Placement, default: number): number
  local numbers = placement.numbers
  return numbers and numbers.Size or default
end

local function pine(mesh: lowpoly.Builder, base: ScenePoint, scale: number)
  lowpoly.cone(mesh, base, 0.16 * scale, 0.6 * scale, 5, TRUNK, 0.1 * scale)
  for tier = 0, 2 do
    local y = base.y + (0.45 + tier * 0.55) * scale
    local radius = (0.95 - tier * 0.24) * scale
    lowpoly.cone(mesh, point(base.x, y, base.z), radius, 1.05 * scale, 6, PINE, nil, tier)
  end
end

-- What plant placed, so the island can take it away again.
export type Planted = {
  instances: { SceneInstance | SceneModelInstance },
  mesh: SceneMeshAsset,
}

-- Stand every tree and rock from the level on the ground, as one model, and
-- give each a hidden box the hiker bumps into.
local function plant(world: SceneWorld, ground: SceneHeightfield, colors: lowpoly.Palette): Planted
  local mesh = lowpoly.builder(colors)
  local instances: { SceneInstance | SceneModelInstance } = {}
  local function block(center: ScenePoint, extent: ScenePoint)
    local box = world:addBox({
      center = center,
      size = extent,
      visible = false,
      layer = "props",
    })
    table.insert(instances, box)
  end
  for _, placement in ipairs(level.placed.tree) do
    local scale = size(placement, 1)
    local y = ground:surface(placement.x, placement.z)
    pine(mesh, point(placement.x, y - 0.1, placement.z), scale)
    block(point(placement.x, y + 1.2 * scale, placement.z), point(scale, 2.4 * scale, scale))
  end
  for index, placement in ipairs(level.placed.rock) do
    local scale = size(placement, 0.6)
    local y = ground:surface(placement.x, placement.z)
    local center = point(placement.x, y + scale * 0.1, placement.z)
    local random = love.math.newRandomGenerator(index)
    lowpoly.blob(mesh, center, point(scale * 1.3, scale * 0.8, scale * 1.1), ROCK, random, 0.25)
    block(center, point(scale * 1.6, scale * 1.4, scale * 1.4))
  end
  local built = lowpoly.build(mesh)
  local model: SceneModelAsset = {
    parts = {
      {
        mesh = built,
      },
    },
  }
  local placed = world:addModel(model, {
    position = point(0, 0, 0),
  })
  table.insert(instances, placed)
  return {
    instances = instances,
    mesh = built,
  }
end

local function create()
  local world = Scene3D.world({ lighting = "daylight" })
  world.sun:setDirection({ x = 0.6, y = -0.65, z = 0.35 })
  local ground = Scene3D.heightmap(level.heightMap.image, {
    low = level.heightMap.low,
    high = level.heightMap.high,
  })
  local groundModel: SceneModelAsset = {
    parts = {
      {
        mesh = Scene3D.groundMesh(ground, level.ground),
      },
    },
  }
  world:addModel(groundModel, {
    position = point(0, 0, 0),
  })
  world:addTerrain(ground, nil, {
    visible = false,
    layer = "ground",
  })
  local sea = Scene3D.waterSurface({
    center = { x = 0, y = level.water, z = 0 },
    size = { x = 80, z = 80 },
    terrain = ground,
    shore = {
      rise = 0.12,
      period = 5,
    },
  })
  local colors = lowpoly.palette(COLORS)
  return {
    world = world,
    ground = ground,
    sea = sea,
    colors = colors,
    planted = plant(world, ground, colors),
  }
end

return {
  create = create,
}
```

`level.placed.tree` and `level.placed.rock` list the objects placed in LDtk,
with their `x` and `z` in world units and the `Size` set on each.
`ground:surface(x, z)` gives the ground's height at a point, so each object
stands on the hill. All the trees and rocks go into one mesh, which the world
draws as one model.

Each object also gets a hidden box on the `props` layer. A tree's box is
taller than the hiker can jump, and a rock's box is low enough to stand on.
Each rock's lumps come from its own random generator, so a rock keeps its
shape from one run to the next.

Build and run it again:

```sh
tua build
love build
```

![The island with four dark green pines and two gray rocks standing on the hill](../assets/tutorials/height-map-island/trees-and-rocks.png)

## 4. Walk on the island

Create `src/hiker.tua`:

```tua title="src/hiker.tua"
local lowpoly = require("lowpoly")

local point = lowpoly.point

local COAT = 1
local SKIN = 2
local DARK = 3
local HAT = 4
local PACK = 5
local COLORS = {
  { 0.86, 0.42, 0.25 },
  { 0.96, 0.8, 0.66 },
  { 0.24, 0.22, 0.3 },
  { 0.95, 0.78, 0.3 },
  { 0.42, 0.55, 0.3 },
}

local SPEED = 4
local JUMP_SPEED = 6
local GRAVITY = 14

-- A small hiker with their feet at the origin, facing +Z: legs, a coat, a
-- head with a nose, a hat, and a pack on their back.
local function figure(): SceneModelAsset
  local mesh = lowpoly.builder(lowpoly.palette(COLORS))
  lowpoly.box(mesh, point(-0.12, 0.25, 0), point(0.16, 0.5, 0.2), DARK)
  lowpoly.box(mesh, point(0.12, 0.25, 0), point(0.16, 0.5, 0.2), DARK)
  lowpoly.cone(mesh, point(0, 0.45, 0), 0.3, 0.75, 6, COAT, 0.18)
  lowpoly.box(mesh, point(0, 0.85, -0.26), point(0.36, 0.5, 0.24), PACK)
  local random = love.math.newRandomGenerator(5)
  lowpoly.blob(mesh, point(0, 1.38, 0), point(0.3, 0.3, 0.3), SKIN, random, 0.04)
  lowpoly.box(mesh, point(0, 1.38, 0.3), point(0.08, 0.08, 0.08), DARK)
  lowpoly.cone(mesh, point(0, 1.58, 0), 0.36, 0.3, 6, HAT, 0.05)
  return {
    parts = {
      {
        mesh = lowpoly.build(mesh),
      },
    },
  }
end

export type Hiker = {
  body: SceneCharacter,
  model: SceneModelInstance,
  yaw: number,
  fall: number,
  grounded: boolean,
}

local function create(world: SceneWorld, feet: ScenePoint, yaw: number): Hiker
  local body = world:addCharacter({
    feet = feet,
    radius = 0.3,
    height = 1.7,
    stepHeight = 0.3,
    maxDrop = 0.6,
    maxSlopeAngle = math.rad(50),
    layer = "actors",
  })
  return {
    body = body,
    model = world:addModel(figure(), {
      position = feet,
      yaw = yaw,
    }),
    yaw = yaw,
    fall = 0,
    grounded = true,
  }
end

-- Walk along x and z, each from -1 to 1 in world space, and jump when asked.
local function update(hiker: Hiker, x: number, z: number, jump: boolean, dt: number)
  local length = math.sqrt(x * x + z * z)
  if length > 1 then
    x, z = x / length, z / length
  end
  local leaving = jump and hiker.grounded
  if leaving then
    hiker.fall = JUMP_SPEED
  elseif hiker.grounded then
    hiker.fall = 0
  else
    hiker.fall = hiker.fall - GRAVITY * dt
  end
  -- On the ground, the hiker follows the slope down instead of falling.
  local follow = hiker.grounded and not leaving
  local motion = hiker.body:move({
    x = x * SPEED * dt,
    y = hiker.fall * dt,
    z = z * SPEED * dt,
  }, follow)
  hiker.grounded = hiker.fall <= 0 and (motion.support ~= nil or hiker.body:support(0.001) ~= nil)

  -- Turn toward the way the hiker walks.
  if length > 0.01 then
    local wanted = math.atan2(x, z)
    local turn = (wanted - hiker.yaw + math.pi) % (2 * math.pi) - math.pi
    hiker.yaw = hiker.yaw + turn * math.min(1, 12 * dt)
  end
  hiker.model:setTransform({
    position = hiker.body:shape().feet,
    yaw = hiker.yaw,
  })
end

return {
  create = create,
  update = update,
}
```

`world:addCharacter` adds an upright capsule that `body:move` slides along
the ground and around the boxes. On the ground, `move` follows the slope down
as far as `maxDrop` instead of falling, and climbs any rise lower than
`stepHeight` without a jump. The hiker's model faces +Z, so `math.atan2(x, z)`
is the turn that faces it along the direction it walks.

In `src/island.tua`, replace the end of `create` so that the island also
returns where the hiker starts:

```tua title="src/island.tua"
  local colors = lowpoly.palette(COLORS)
  local start = level.placed.start[1]
  return {
    world = world,
    ground = ground,
    sea = sea,
    water = level.water,
    colors = colors,
    planted = plant(world, ground, colors),
    start = point(start.x, ground:surface(start.x, start.z), start.z),
    -- An LDtk heading turns clockwise from +X, and the hiker faces +Z.
    startYaw = math.pi / 2 - math.rad(start.headingDegrees or 0),
  }
end
```

Replace `src/main.tua`:

```tua title="src/main.tua"
local Island = require("island")
local island = Island.create()
local hiker = require("hiker")

local controls = input({
  controls = {
    left = { "key:left", "key:a", "button:dpleft", "axis:leftx-" },
    right = { "key:right", "key:d", "button:dpright", "axis:leftx+" },
    forward = { "key:up", "key:w", "button:dpup", "axis:lefty-" },
    back = { "key:down", "key:s", "button:dpdown", "axis:lefty+" },
    jump = { "key:space", "button:a" },
    turnLeft = { "key:q", "button:leftshoulder" },
    turnRight = { "key:e", "button:rightshoulder" },
  },
  pairs = {
    move = { "left", "right", "forward", "back" },
  },
  deadzone = 0.25,
})

local walker = hiker.create(island.world, island.start, island.startYaw)
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(32) })
-- The camera circles the hiker. At yaw 0 it stands south of the hiker (+Z)
-- and looks north.
local orbit = {
  yaw = 0,
  distance = 15,
  height = 12,
}
-- The point the camera looks at, one unit above the hiker's feet.
local focus = {
  x = island.start.x,
  y = island.start.y + 1,
  z = island.start.z,
}

local function aim()
  local width, height = love.graphics.getDimensions()
  camera:setViewport(0, 0, width, height)
  camera:lookAt({
    x = focus.x + math.sin(orbit.yaw) * orbit.distance,
    y = focus.y + orbit.height,
    z = focus.z + math.cos(orbit.yaw) * orbit.distance,
  }, focus)
end

function love.load()
  controls:attach()
end

function love.update(dt: number)
  controls:update()
  island.sea:update(dt, { x = 0.8, z = 0.3 })
  orbit.yaw = orbit.yaw + (controls:get("turnLeft") - controls:get("turnRight")) * 2 * dt

  -- Turn the stick into a world direction: up walks away from the camera.
  local x, y = controls:get("move")
  local c, s = math.cos(orbit.yaw), math.sin(orbit.yaw)
  local walkX, walkZ = c * x + s * y, c * y - s * x
  -- Stay out of water deeper than the hiker's knees.
  local feet = walker.body:shape().feet
  if island.ground:surface(feet.x + walkX * 0.5, feet.z + walkZ * 0.5) < island.water - 0.5 then
    walkX, walkZ = 0, 0
  end
  hiker.update(walker, walkX, walkZ, controls:pressed("jump"), dt)

  -- Ease the camera after the hiker.
  feet = walker.body:shape().feet
  local blend = 1 - math.exp(-6 * dt)
  focus = {
    x = focus.x + (feet.x - focus.x) * blend,
    y = focus.y + (feet.y + 1 - focus.y) * blend,
    z = focus.z + (feet.z - focus.z) * blend,
  }
end

function love.draw()
  love.graphics.clear(0.62, 0.8, 0.92)
  aim()
  island.world:draw(camera, "solid", function(frame: SceneFrame)
    frame:water(island.sea)
  end)
end

function love.quit()
  island.sea:release()
  island.world:release()
end
```

Scene3D views are right-handed. Seen from above with north (−Z) at the top,
+X is to the right and +Z is down, as in LDtk. At yaw 0 the camera stands
south of the hiker and looks north, so the stick's up walks toward −Z and its
right toward +X. Turning the stick by the camera's yaw keeps up pointing away
from the camera after **Q** or **E** circles it.

Each frame, the game checks the ground half a unit ahead of the hiker. Where
it lies more than half a unit under the water, the hiker stays put.
`controls:attach()` passes key presses to the controls as they happen, so a
quick tap of the jump key between two frames still counts.

| Action | Keyboard | Controller |
| --- | --- | --- |
| Walk | WASD or arrow keys | Left stick or D-pad |
| Jump | Space | A |
| Circle the camera | Q and E | Shoulder buttons |

Build and run it. Hold **W** to walk away from the camera and **D** to walk to
its right. Climb the hill, jump onto a rock, and walk down to the beach: the
hiker stops where the water gets deep.

## 5. Move a tree while the game runs

In `src/island.tua`, add a type for the island above `create`, and declare
that `create` returns it:

```tua title="src/island.tua"
export type Island = {
  world: SceneWorld,
  ground: SceneHeightfield,
  sea: SceneWaterSurface,
  water: number,
  colors: lowpoly.Palette,
  planted: Planted,
  start: ScenePoint,
  startYaw: number,
}

local function create(): Island
```

Then replace the `return` at the end of the file with a function that plants
the trees and rocks again:

```tua title="src/island.tua"
-- Under `tua dev`, saving maps/island.ldtk bakes the level module again. Once
-- it reloads, level.placed hands out new arrays: take the old trees and rocks
-- away and plant the new ones. Returns whether anything changed.
local seen = level.placed.tree
local function replant(island: Island): boolean
  if level.placed.tree == seen then
    return false
  end
  seen = level.placed.tree
  for _, instance in ipairs(island.planted.instances) do
    island.world:remove(instance)
  end
  island.planted.mesh:release()
  island.planted = plant(island.world, island.ground, island.colors)
  return true
end

return {
  create = create,
  replant = replant,
}
```

In `src/main.tua`, call it at the start of `love.update`, after
`controls:update()`:

```tua title="src/main.tua"
  if Island.replant(island) then
    print("island: planted the saved level")
  end
```

Run the game with `tua dev` instead of `tua build` and `love build`:

```sh
tua dev
```

Open `maps/island.ldtk` in LDtk. Drag a tree to a new spot, or change its
`Size`, and save. `tua dev` bakes the level again and reloads the level
module in the running game, and the tree moves:

```text
[tua dev] reloaded generated.island.level
island: planted the saved level
```

After a reload, `level.placed` hands out new arrays, so `replant` compares
the array it last saw with the current one. It removes the old placements,
releases the old mesh and plants the saved level.

Saving the height image bakes the level again too, but this game reads the
image only once, when it starts. Restart it to see a new shape, or see
[Reshape the ground while the game runs](../features/experimental-3d/surfaces.md#reshape-the-ground-while-the-game-runs).

## 6. Give it the pixel look

In `src/main.tua`, turn on tilt-shift after creating the camera:

```tua title="src/main.tua"
-- Keep a band across the middle sharp and blur above and below it.
camera:setTiltShift({
  center = 0.55,
  width = 0.3,
  falloff = 0.35,
  blur = 0.006,
})
```

In `aim`, set the resolution after `camera:setViewport`:

```tua title="src/main.tua"
  -- Draw the scene a quarter as tall as the window, so each scene pixel is a
  -- 4 x 4 block.
  camera:setResolution(math.floor(height / 4))
```

`setResolution` draws the scene at a quarter of the window's height and
stretches it back with square pixels. A height that divides the window's
height evenly keeps every pixel the same size. Tilt-shift keeps a band across
the middle of the view sharp, where the hiker walks, and blurs above and
below it. A narrow field of view seen from high up, as this camera has, helps
the island look like a small model. [The lens page](../features/experimental-3d/lens.md)
covers both settings and adds depth of field.

Build and run the game once more. The image at the top of this page shows the result.

## Where next

- Paint `maps/island-height.png` in an image editor to reshape the island, and change the ground colors in `maps/island.json`. See [Color the ground and preview it in LDtk](../features/levels/authoring.md#color-the-ground-and-preview-it-in-ldtk).
- Add your own LDtk objects, such as a cabin or a dock, in [Place entities and draw routes in LDtk](../features/levels/authoring.md#place-entities-and-draw-routes-in-ldtk).
- Step the hill into shelves: paint Ramp or Wall cells on the Terrain layer in LDtk, and pass `terrace = level.terrace` to `Scene3D.heightmap`. See [Step the ground into terraces](../features/levels/authoring.md#step-the-ground-into-terraces).
- Lay a path: paint Path cells on the Ground layer in LDtk and save. The ground already draws `level.ground`, so the path appears after the next build. See [Paint the ground's texture in LDtk](../features/levels/authoring.md#paint-the-grounds-texture-in-ldtk).
- Read the [island example](https://github.com/Kyonru/tua/tree/main/examples/3d/scene3d-island) for swimming, gliding and climbing, a boat, a conversation, and lighting profiles for slower hardware.
