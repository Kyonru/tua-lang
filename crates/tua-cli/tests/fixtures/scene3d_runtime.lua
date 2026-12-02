local scene = require("tuascene3d")
local world = scene.world()
local bridge = world:addBox({ center = { x = 0, y = 3, z = 0 }, size = { x = 8, y = 1, z = 4 } })
local camera = scene.camera({ projection = "orthographic", span = 10 })
camera:setViewport(20, 40, 200, 100)
camera:lookAt({ x = 0, y = 8, z = 0 }, { x = 0, y = 0, z = 0 })
local ray = camera:screenRay(120, 90)
local deck = assert(world:raycast(ray, 5))
assert(deck.instance == bridge and deck.normal.y == 1 and deck.point.y == 3.5)
local crate = world:addBox({
  center = { x = deck.point.x, y = deck.point.y + 0.5, z = deck.point.z },
  size = { x = 2, y = 1, z = 1 },
})
assert(world:raycast(ray, 3.5).instance == crate)
assert(world:raycast(ray, 3.49) == nil)
local under = { origin = { x = 0, y = 1, z = -10 }, direction = { x = 0, y = 0, z = 4 } }
assert(world:raycast(under, 30) == nil)
under.origin.y = 4
local side = assert(world:raycast(under, 30))
assert(side.distance == 9.5 and side.normal.z == -1)
under.origin.z = 0
local inside = assert(world:raycast(under, 0))
assert(inside.inside and inside.distance == 0)

local contactWorld = scene.world()
local boxSize = { x = 2, y = 2, z = 2 }
for _, field in ipairs({ "center", "size", "color" }) do
  local invalid = { center = deck.point, size = boxSize }
  invalid[field] = 42
  local ok, message = pcall(contactWorld.addBox, contactWorld, invalid)
  assert(not ok and message:find("addBox." .. field, 1, true))
end
local handle = contactWorld:addBox({ center = { x = 0, y = 0, z = 0 }, size = boxSize })
local origin = { x = -3, y = 0, z = -2 }
for _, scale in ipairs({ 1, 1e-250, 1e250 }) do
  local hit = assert(contactWorld:raycast({
    origin = origin,
    direction = { x = scale, y = 0, z = scale },
  }, 3))
  assert(hit.instance == handle and hit.normal.x == -1)
  assert(math.abs(hit.distance - math.sqrt(8)) < 1e-12)
  assert(math.abs(hit.point.x + 1) < 1e-12 and math.abs(hit.point.z) < 1e-12)
end

local function rejectsRay(input, limit, diagnostic)
  local ok, message = pcall(contactWorld.raycast, contactWorld, input, limit)
  assert(not ok and message:find(diagnostic, 1, true), tostring(message))
end

rejectsRay(nil, 1, "raycast expects a ray")
rejectsRay({ direction = origin }, 1, "raycast.origin")
rejectsRay({ origin = origin, direction = { x = math.huge, y = 0, z = 0 } }, 1, "raycast.direction")
rejectsRay({ origin = origin, direction = { x = 0, y = 0, z = 0 } }, 1, "raycast.direction")
rejectsRay(ray, -1, "raycast.maxDistance")

for _, axis in ipairs({ "x", "y", "z" }) do
  for _, sign in ipairs({ -1, 1 }) do
    local origin = { x = 0, y = 0, z = 0 }
    origin[axis] = sign
    for _, direction in ipairs({
      { x = 1, y = 0, z = 0 },
      { x = -1, y = 0, z = 0 },
      { x = 0, y = 1, z = 0 },
      { x = 0, y = -1, z = 0 },
      { x = 0, y = 0, z = 1 },
      { x = 0, y = 0, z = -1 },
    }) do
      local contact = assert(contactWorld:raycast({ origin = origin, direction = direction }, 0))
      assert(contact.instance == handle and not contact.inside and contact.distance == 0)
      assert(contact.normal[axis] == sign)
    end
  end
end
local corner = assert(contactWorld:raycast({
  origin = { x = -1, y = 1, z = 1 },
  direction = { x = 0, y = -1, z = 0 },
}, 0))
assert(not corner.inside and corner.normal.x == -1 and corner.normal.y == 0)
assert(inside.normal.x == 0 and inside.normal.y == 0 and inside.normal.z == 0)

local perspective = scene.camera({ projection = "perspective", fovY = math.pi / 2 })
perspective:setViewport(20, 40, 200, 100)
local projected = perspective:project({ x = 4, y = 2, z = 10 })
assert(projected.visible and projected.depth == 10)
assert(math.abs(projected.x - 140) < 1e-9 and math.abs(projected.y - 80) < 1e-9)
local pick = perspective:screenRay(projected.x, projected.y)
assert(pick.origin.x == 0 and pick.origin.z == 0)
assert(math.abs(pick.direction.x / pick.direction.z - 0.4) < 1e-9)
assert(math.abs(pick.direction.y / pick.direction.z - 0.2) < 1e-9)
assert(not perspective:project({ x = 0, y = 0, z = 0.005 }).visible)
assert(perspective:project({ x = 0, y = 0, z = -1 }).x == nil)
assert(not pcall(scene.camera, { projection = "perspective", fovY = math.pi }))
local top = camera:project(deck.point)
assert(top.visible and top.x == 120 and top.y == 90 and top.depth == 4.5)

local crossing = scene.world()
crossing:addBox({ center = { x = 0, y = 0, z = 0 }, size = { x = 2, y = 2, z = 2 } })
local lines = 0
local farthest = 0
love = {
  graphics = {
    push = function() end,
    pop = function() end,
    intersectScissor = function() end,
    line = function(ax, ay, bx, by)
      lines = lines + 1
      farthest = math.max(farthest, math.abs(ax - 120), math.abs(bx - 120))
      assert(ay == ay and by == by)
    end,
  },
}
crossing:draw(perspective)
assert(lines == 8 and math.abs(farthest - 5000) < 1e-6)

-- Exercise the same typed integrator used by the interactive beacon.
local falling = require("falling")
world:addBox({ center = { x = 0, y = -0.25, z = 0 }, size = { x = 24, y = 0.5, z = 24 } })
local body = falling.create(2, 4.5, 0)
falling.update(body, world, 0.1)
assert(not body.grounded and math.abs(body.feet.y - 4.44) < 0.000001)
falling.update(body, world, 1)
assert(body.grounded and body.feet.y == 3.5 and body.velocityY == 0)
body.feet.z = 3
falling.update(body, world, 0.1)
assert(not body.grounded and body.feet.y > 3 and body.velocityY < 0)
falling.update(body, world, 1)
assert(body.grounded and body.feet.y == 0)
body.feet.z = 0
falling.update(body, world, 0.1)
assert(body.grounded and body.feet.y == 0, "walking underneath must not select the deck")
local below = falling.create(2, 1.5, 0)
falling.update(below, world, 1)
assert(below.grounded and below.feet.y == 0)
local onCrate = falling.create(0, 8, 0)
falling.update(onCrate, world, 2)
assert(onCrate.grounded and onCrate.feet.y == 4.5, "large steps must land on the nearest top")
