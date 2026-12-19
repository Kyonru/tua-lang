---
icon: lucide/map-pin
---

# 1. Build a walkable courtyard

Start with the project setup in the [series overview](index.md#set-up-the-project).

## Build the terrain and obstacles

Create `src/yard.tua`. The heightfield samples 13 × 9 vertices at construction.
The interior is flat at Y = 0, and the outer samples rise slightly. X and Z are
horizontal and Y is up. Think of one world unit as roughly one meter in this game.
A character's feet sit at the bottom of its upright capsule. A box or ramp uses
the center of its bounds, so subtract or add half its size to find a face.

The ramp rises along +X from X = 3 to X = 7. At the high end its surface is at
Y = 1.4. The platform starts at X = 7 with its top at Y = 1.4 and the same Z
span. These shared edges let the player cross the seam on foot.

```tua title="src/yard.tua"
local function create()
  local world = Scene3D.world()
  local field = Scene3D.heightfield({
    originX = -10,
    originZ = -8,
    cellsX = 12,
    cellsZ = 8,
    spacingX = 2,
    spacingZ = 2,
  }, function(x: number, z: number): number
    if x == -10 or x == 14 or math.abs(z) == 8 then
      return 0.3
    end
    return 0
  end)
  world:addTerrain(field, { color = { 0.32, 0.55, 0.37 } }, { layer = "ground" })
  world:addRamp({
    center = { x = 5, y = 0.7, z = -4 },
    size = { x = 4, y = 1.4, z = 2.6 },
    layer = "ground",
    color = { 0.65, 0.52, 0.33 },
  })
  world:addBox({
    center = { x = 8, y = 0.7, z = -4 },
    size = { x = 2, y = 1.4, z = 2.6 },
    layer = "ground",
    color = { 0.92, 0.74, 0.41 },
  })
  world:addBox({
    center = { x = 1.7, y = 1.1, z = -6 },
    size = { x = 3.6, y = 2.2, z = 0.4 },
    layer = "cover",
    color = { 0.26, 0.49, 0.77 },
  })
  world:addBox({
    center = { x = 2.5, y = 1.1, z = 0 },
    size = { x = 3, y = 2.2, z = 0.4 },
    layer = "cover",
    color = { 0.26, 0.49, 0.77 },
  })
  local gate = world:addBox({
    center = { x = 0, y = 3.5, z = 0 },
    size = { x = 2, y = 2.2, z = 0.4 },
    layer = "cover",
    color = { 0.96, 0.54, 0.16 },
  })
  local gateOpen = true
  local function toggleGate(): boolean
    gateOpen = not gateOpen
    gate:setTransform({ center = { x = 0, y = gateOpen and 3.5 or 1.1, z = 0 } })
    return gateOpen
  end
  return { world = world, toggleGate = toggleGate }
end

return { create = create }
```

Terrain, ramp, platform, walls and gate all participate in world collisions.
Their `ground` and `cover` layers give queries a way to select them. Raising the
gate moves its collider with the visible box. A decorative box can opt out with
`collision = false`. The painted actors in later stages are draw submissions.
Only their registered capsules participate in queries.

## Add a fixed camera

Replace the setup probe in `src/main.tua` with a fixed camera.

```tua title="src/main.tua"
local yard = require("yard").create()
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(55) })
camera:lookAt({ x = 11, y = 12, z = -16 }, { x = 1, y = 0, z = -1 })

function love.load()
  love.window.setTitle("Scene3D Courtyard")
end

function love.keypressed(key: string)
  if key == "g" then
    yard.toggleGate()
  elseif key == "escape" then
    love.event.quit()
  end
end

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera:setViewport(0, 0, width, height)
  yard.world:draw(camera, "solid")
  love.graphics.print("G gate   Esc quit", 12, 12)
end

function love.quit()
  yard.world:release()
end
```

## Try the gate and ramp

Run `tua check`, `tua build` and `tua dev`. Press **G** to lower or raise the orange
gate and **Esc** to quit. The ramp should meet the top of the tan platform, and the
lowered gate should land beside the blue divider.

[Next chapter](move-the-player.md) · [Series overview](index.md)
