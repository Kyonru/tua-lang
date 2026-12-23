-- Run from build/ with lua ../tests/movement.lua.
local Collision = require("tuacollision")
local Movement = require("movement")
local world = Collision.new({ layers = { "wall", "player" } })
local floor = world:add({
  layer = "wall",
  owner = "ledge",
  x = -128,
  y = 0,
  width = 128,
  height = 16,
})
local actor = world:add({
  layer = "player",
  owner = "runner",
  x = 0,
  y = 0,
  width = 10,
  height = 12,
})
local dt = 1 / 120

local function start(x, y)
  world:update(actor, x, y)
  return Movement.new(world, actor, { layers = { "wall" } })
end

local function leaveLedge(delay)
  local runner = start(-10, -12)
  for _ = 1, 20 do
    runner.step(dt, 1, false)
    if not runner.state.grounded then
      break
    end
  end
  assert(not runner.state.grounded)
  for _ = 1, delay do
    runner.step(dt, 1, false)
  end
  runner.step(dt, 1, true)
  return runner.state.vy
end

assert(leaveLedge(5) < 0, "lost jump grace")
assert(leaveLedge(16) > 0, "late press enabled a midair jump")

-- Press before landing. The buffer should launch once, after touching down.
local falling = start(-96, -25)
local landed = false
for tick = 1, 28 do
  falling.step(dt, 0, tick == 14)
  if falling.state.grounded then
    landed = true
  end
  assert(landed or falling.state.vy >= 0, "buffer fired before landing")
end
assert(landed and falling.state.vy < 0, "buffered jump was lost")

-- Aim changes direction, never the total distance of a free dash.
world:remove(floor)
for dx = -1, 1 do
  for dy = -1, 1 do
    local runner = start(0, 0)
    runner.step(dt, 0, false, { x = dx, y = dy })
    for _ = 2, 18 do
      runner.step(dt, 0, false)
    end
    local horizontal = dx
    if dx == 0 and dy == 0 then
      horizontal = 1
    end
    assert(actor.x * dy == actor.y * horizontal)
    local distance = math.sqrt(actor.x * actor.x + actor.y * actor.y)
    assert(distance > 81 and distance < 83 and not runner.state.ready)
    runner.step(dt, 0, false, { x = 1, y = 0 })
    assert(runner.state.remaining == 0, "dash recharged in the air")
  end
end
world:close()
print("Movement checks passed")
