local Screens = require("tuascreens")
local input = require("baton").new

local keys = {}
local mouseX = 20
local calls = 0
local function host()
  calls = calls + 1
end
love = {
  keypressed = host,
  keyboard = {
    isDown = function(key)
      return keys[key] == true
    end,
  },
  mouse = {
    getPosition = function()
      return mouseX, 100
    end,
    isDown = function()
      return false
    end,
  },
}

local function tap(key)
  love.keypressed(key, key, false)
  love.keyreleased(key, key)
end

local global = input({ controls = { debug = { "key:f3" } } })
local first = input({
  controls = {
    fire = { "key:return", "mouse:1" },
    left = { "key:a" },
    right = { "key:d" },
    up = { "key:w" },
    down = { "key:s" },
    select = { "wheel:down" },
  },
  pairs = { move = { "left", "right", "up", "down" } },
  pointer = true,
})
local second = input({ controls = { jump = { "key:space" } } })
local menu = input({ controls = { resume = { "key:return" } } })
local stack = Screens.new()
local shots = 0
local jumps = 0
local game = {
  controls = { first, second },
  update = function()
    if first:pressed("fire") then
      shots = shots + 1
    end
    if second:pressed("jump") then
      jumps = jumps + 1
    end
  end,
}
local pause = {
  controls = menu,
  updateBelow = true,
  update = function()
    if menu:pressed("resume") then
      stack:pop()
    end
  end,
}

global:attach()
assert(
  not pcall(stack.switch, stack, { controls = global }),
  "a screen cannot take a global player"
)
stack:switch(game)
tap("return")
stack:update(0)
stack:update(0)
assert(shots == 0, "opening input must be consumed on the skipped frame")
tap("return")
tap("space")
keys.d = true
stack:update(0)
assert(shots == 1 and jumps == 1 and first:down("move"))
assert(calls == 3, "the LÖVE handler still runs once per event")

-- An overlay can leave the simulation running and block all game input.
love.wheelmoved(0, -1)
tap("space")
stack:push(pause)
assert(not first:down("move") and first:get("move") == 0 and not first:pressed("fire"))
stack:update(0)
tap("space")
love.mousepressed(1, 2, 1)
love.mousereleased(1, 2, 1)
love.wheelmoved(0, -1)
mouseX = 80
tap("f3")
stack:update(0)
global:update()
assert(global:pressed("debug") and shots == 1 and jumps == 1)
assert(not second:pressed("jump") and not first:down("right"))
keys["return"] = true
love.keypressed("return", "return", false)
stack:update(0)
assert(stack:current() == game)
stack:update(0)
local dx = first:pointerDelta()
local _, scroll = first:wheelDelta()
assert(dx == 0 and scroll == 0 and not first:pressed("select"))
assert(first:down("fire") and not first:pressed("fire") and shots == 1 and jumps == 1)
keys["return"] = false
love.keyreleased("return", "return")
stack:update(0)
tap("return")
stack:update(0)
assert(shots == 2)

-- Only a continuous chain of inputBelow overlays lets taps through.
-- Listing the same player twice must not consume the first poll's edges.
local hud = { controls = first, inputBelow = true, updateBelow = true }
stack:push(hud)
stack:update(0)
tap("return")
tap("space")
stack:update(0)
assert(shots == 3 and jumps == 2)
stack:push(pause)
stack:push({ inputBelow = true, updateBelow = true })
stack:update(0)
tap("space")
stack:update(0)
assert(jumps == 2)
stack:pop()
stack:pop()
stack:pop()
stack:update(0)

-- Failed entries preserve the active player and its buffered events.
tap("space")
assert(not pcall(stack.push, stack, {
  controls = menu,
  enter = function()
    error("failed entry")
  end,
}))
assert(not pcall(stack.switch, stack, { controls = { first, 2 } }))
assert(stack:current() == game)
stack:update(0)
assert(jumps == 3)
local other = Screens.new()
assert(not pcall(other.switch, other, { controls = first }))
assert(other:depth() == 0)

-- Failed exits still release the outgoing player. The new screen can play.
stack:push({
  controls = menu,
  leave = function()
    error("failed leave")
  end,
})
assert(not pcall(stack.pop, stack))
stack:update(0)
tap("space")
stack:update(0)
assert(jumps == 4)
stack:push(pause)
stack:reset({})
assert(not first:down("move"))
other:switch(game)
other:update(0)
tap("return")
other:update(0)
assert(shots == 4)
other:close()
stack:close()

-- Live edits must respect the same ownership checks as a new visit.
local mutable = {}
local live = Screens.new()
live:switch(mutable)
live:update(0)
mutable.controls = global
assert(not pcall(live.update, live, 0))
live:close()
tap("f3")
global:update()
assert(global:pressed("debug"))
global:detach()
assert(love.keypressed == host and love.wheelmoved == nil)
-- A device may fail on entry or when the previous screen resumes.
local recovery = Screens.new()
local original = love.keyboard.isDown
local function failPoll()
  error("device unavailable")
end

local title = {}
recovery:switch(title)
love.keyboard.isDown = failPoll
assert(not pcall(recovery.switch, recovery, game))
assert(recovery:current() == title and love.keypressed == host)
love.keyboard.isDown = original
recovery:switch(game)
recovery:update(0)
love.keyboard.isDown = failPoll
assert(not pcall(recovery.switch, recovery, { controls = first }))
assert(recovery:current() == game)
love.keyboard.isDown = function(key)
  if key == "space" then
    failPoll()
  end
  return original(key)
end
tap("return")
assert(not pcall(recovery.switch, recovery, { controls = { first, second } }))
assert(recovery:current() == game)
love.keyboard.isDown = original
recovery:update(0)
assert(shots == 5, "a later device failure must preserve earlier players' taps")
recovery:push(pause)
love.keyboard.isDown = failPoll
assert(not pcall(recovery.pop, recovery))
recovery:close()
assert(love.keypressed == host and love.wheelmoved == nil)
love.keyboard.isDown = original

-- Neither pointer movement nor a transition key should retrigger a held pad.
local heldA = true
local pad = {
  isGamepadDown = function(_, button)
    return button == "a" and heldA
  end,
}
local mixed = input({
  controls = {
    jump = { "button:a" },
    run = { "key:w" },
  },
  pointer = true,
  joystick = pad,
})
local play = Screens.new()
play:switch({ controls = mixed })
play:update(0)
play:push({
  update = function()
    play:pop()
  end,
})
play:update(0)
mouseX = 120
play:update(0)
assert(mixed:down("jump") and not mixed:pressed("jump"))
play:update(0)
assert(not mixed:pressed("jump"))
keys.w = true
love.keypressed("w", "w", false)
play:update(0)
assert(mixed:pressed("run") and mixed:down("jump") and not mixed:released("jump"))
keys.w = false
love.keyreleased("w", "w")
play:update(0)
assert(not mixed:pressed("jump"))
heldA = false
love.gamepadreleased(pad, "a")
play:update(0)
assert(mixed:released("jump"))
love.gamepadpressed(pad, "a")
love.gamepadreleased(pad, "a")
play:update(0)
assert(mixed:pressed("jump") and mixed:released("jump"))
play:close()
assert(love.keypressed == host and love.gamepadpressed == nil)

print("Screen input checks passed")
