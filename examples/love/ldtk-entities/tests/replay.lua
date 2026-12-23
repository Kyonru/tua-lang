-- 60 Hz keyboard replay. Every jump starts and ends between polls.
local game = require("__tua_replay_game")
local layers = require("generated.tiles.layers")
local placed = require("generated.entities.level").placed

local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    context.key("d", true)
  elseif frame == 100 then
    tap(context, "space")
  elseif frame == 203 then
    -- Turn back from the lower chest.
    context.key("d", false)
    context.key("a", true)
  elseif frame == 223 or frame == 256 then
    tap(context, "space")
  elseif frame == 276 then
    context.key("a", false)
  elseif frame == 282 then
    -- Jump straight up the shaft, then steer toward the gem.
    tap(context, "up")
  elseif frame == 300 then
    context.key("right", true)
  elseif frame == 318 then
    context.key("right", false)
  elseif frame == 342 then
    context.key("right", true)
    tap(context, "space")
  elseif frame == 397 then
    -- Leave the high chest and cross the middle passage.
    context.key("right", false)
    context.key("left", true)
  elseif frame == 423 or frame == 590 then
    tap(context, "space")
  elseif frame == 448 then
    context.key("left", false)
  elseif frame == 480 then
    context.key("left", true)
    tap(context, "space")
  elseif frame == 669 then
    context.key("left", false)
    tap(context, "e")
  elseif frame == 671 then
    tap(context, "r")
    context.key("tab", true)
    context.pointer(232, 300, false)
  elseif frame == 673 then
    context.key("tab", false)
    context.key("a", true)
    context.key("d", true)
  elseif frame == 674 then
    context.key("d", false)
  end
end

local function afterFrame(context)
  local frame = context.frame
  local run = game.current()
  if frame == 105 then
    assert(not run.character.grounded and run.player.y < 356)
  elseif frame == 202 then
    assert(run.treasures == 1 and run.life == 3)
  elseif frame == 341 then
    assert(run.collected[placed.item[1].id] and run.treasures == 2)
  elseif frame == 396 then
    assert(run.treasures == 3 and run.player.y == 196 and not run.won)
  elseif frame == 668 then
    assert(run.atPortal and run.life == 2)
  elseif frame == 670 then
    assert(run.won and run.player.x == 131 and run.player.y == 100)
  elseif frame == 672 then
    assert(run.time == 0 and run.treasures == 0 and run.life == 3 and not run.won)
  elseif frame == 673 then
    assert(run.player.x == 67 and run.time > 0)
  end
end

local function verify(context)
  assert(context.frame >= 700)
  local run = game.current()
  assert(run.player.x == 32 and run.character.grounded, "left wall should stop the player")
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

return { beforeFrame = beforeFrame, afterFrame = afterFrame, verify = verify }
