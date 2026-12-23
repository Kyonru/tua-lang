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
    tap(context, "x")
  elseif frame == 91 then
    tap(context, "space")
  elseif frame == 198 then
    -- Turn back from the lower chest.
    context.key("d", false)
    context.key("a", true)
  elseif frame == 223 then
    tap(context, "space")
  elseif frame == 270 then
    context.key("a", false)
  elseif frame == 282 then
    context.key("a", true)
    tap(context, "z")
  elseif frame == 303 then
    context.key("a", false)
  elseif frame == 313 then
    -- Aim up for just the press, then steer right toward the gem.
    context.key("up", true)
    tap(context, "lshift")
    context.key("up", false)
  elseif frame == 323 then
    context.key("right", true)
  elseif frame == 328 then
    tap(context, "x") -- A second midair burst must be ignored.
  elseif frame == 340 then
    context.key("right", false)
  elseif frame == 358 then
    context.key("right", true)
    tap(context, "space")
  elseif frame == 370 then
    -- Dash diagonally at the top of the jump to clear the high ledge.
    context.key("w", true)
    tap(context, "x")
  elseif frame == 371 then
    context.key("w", false)
  elseif frame == 424 then
    context.key("right", false)
    context.key("left", true)
  elseif frame == 454 or frame == 609 then
    tap(context, "space")
  elseif frame == 482 then
    context.key("left", false)
  elseif frame == 508 then
    context.key("left", true)
    tap(context, "space")
  elseif frame == 690 then
    context.key("left", false)
    tap(context, "e")
  elseif frame == 692 then
    tap(context, "r")
    context.key("tab", true)
    context.pointer(232, 300, false)
  elseif frame == 694 then
    context.key("tab", false)
    context.key("a", true)
    context.key("d", true)
  elseif frame == 695 then
    context.key("d", false)
  elseif frame == 721 or frame == 738 then
    tap(context, "space")
  end
end

local function afterFrame(context)
  local frame = context.frame
  local run = game.current()
  local motion = run.character.state
  if frame == 4 then
    assert(not motion.ready and motion.vx > 500)
  elseif frame == 97 then
    assert(not motion.grounded and run.player.y < 356)
  elseif frame == 197 then
    assert(run.treasures == 1 and run.life == 3)
  elseif frame == 317 then
    assert(motion.vy < -500 and motion.vx == 0)
  elseif frame == 328 then
    assert(not motion.ready and motion.remaining == 0)
  elseif frame == 357 then
    assert(run.collected[placed.item[1].id] and motion.grounded and motion.ready)
  elseif frame == 423 then
    assert(run.treasures == 3 and run.player.y == 196 and not run.won)
  elseif frame == 689 then
    assert(run.atPortal and run.life == 2)
  elseif frame == 691 then
    assert(run.won and run.player.x == 131 and run.player.y == 100)
  elseif frame == 693 then
    assert(run.time == 0 and run.treasures == 0 and run.life == 3 and not run.won)
  elseif frame == 694 then
    assert(run.player.x == 67 and run.time > 0)
  elseif frame == 720 then
    assert(run.player.x == 32 and motion.grounded, "left wall should stop the player")
  elseif frame == 737 then
    assert(motion.sliding and motion.vy <= 60)
  end
end

local function verify(context)
  assert(context.frame == 740)
  local run = game.current()
  assert(run.character.state.vx > 0 and run.player.x > 32, "wall jump must push away")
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
