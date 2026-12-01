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
