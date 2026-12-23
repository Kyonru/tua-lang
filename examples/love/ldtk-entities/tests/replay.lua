local layers = require("generated.tiles.layers")
local placed = require("generated.entities.level").placed

local function beforeFrame(context)
  local enemy = placed.enemy[1]
  context.pointer(enemy.x, 52 + enemy.z - 8, false)
  context.key("tab", context.frame == 2)
end

local function verify()
  assert(#layers.background.tiles == 410 and #layers.walls.tiles == 1397)
  assert(layers.background.tiles[1].alpha == 0.2)
  local first = layers.walls.tiles[1]
  assert(first.x == 16 and first.y == 32 and first.u == 0 and first.v == 112)
  assert(#placed.wall == 1069 and #placed.enemy == 3)
  assert(placed.portal[1].refs.destination == placed.portal[2].id)
  assert(placed.portal[2].refs.destination == placed.portal[1].id)
  local enemy = placed.enemy[1]
  assert(enemy.numbers.life == 10 and #enemy.points == 5)
  assert(enemy.points[1].x == 296 and enemy.points[1].z == 248)
end

return { beforeFrame = beforeFrame, verify = verify }
