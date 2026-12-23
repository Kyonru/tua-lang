local mouseX, mouseY = 10, 20
local positionReads = 0

love = {
  keyboard = {
    isDown = function()
      return false
    end,
    isScancodeDown = function()
      return false
    end,
  },
  mouse = {
    getPosition = function()
      positionReads = positionReads + 1
      return mouseX, mouseY
    end,
    isDown = function()
      return false
    end,
  },
}

local baton = require("baton")

local disabled = baton.new({ controls = {} })
disabled:update()
assert(positionReads == 0, "disabled pointer tracking must not poll the mouse")
local ok, err = pcall(function()
  disabled:pointer()
end)
assert(not ok and tostring(err):find("Pointer tracking is not enabled", 1, true))

local joystick = {
  getAxis = function()
    return 0
  end,
  getGamepadAxis = function(_, axis)
    return axis == "rightx" and 0.75 or 0
  end,
}

local controls = baton.new({
  controls = {
    aimRight = { "axis:rightx+" },
  },
  joystick = joystick,
  pointer = true,
})

assert(positionReads == 1, "pointer initialization should poll exactly once")
local x, y = controls:pointer()
local dx, dy = controls:pointerDelta()
assert(x == 10 and y == 20)
assert(dx == 0 and dy == 0)

controls:update()
assert(positionReads == 2, "each enabled update should poll exactly once")
assert(controls:getActiveDevice() == "joy")

mouseX, mouseY = 14, 17
controls:update()
x, y = controls:pointer()
dx, dy = controls:pointerDelta()
assert(positionReads == 3)
assert(x == 14 and y == 17)
assert(dx == 4 and dy == -3)
assert(controls:getActiveDevice() == "kbm")

local held = {}
love.keyboard.isDown = function(key)
  return held[key] == true
end
love.keyboard.isScancodeDown = love.keyboard.isDown

local bindings = {
  controls = {
    jump = { "key:space", "key:return" },
    left = { "key:a", "sc:q" },
    right = { "key:d" },
    up = { "sc:w" },
    down = { "key:s" },
  },
  pairs = { move = { "left", "right", "up", "down" } },
}
local player = baton.new(bindings)
local polling = baton.new(bindings)
player:keypressed("space", "space", false)
player:keyreleased("space", "space")
assert(not player:pressed("jump"), "callbacks must not change the published frame")
player:update()
polling:update()
assert(player:pressed("jump") and player:released("jump"))
assert(not player:down("jump") and player:get("jump") == 0)
assert(not polling:pressed("jump") and not polling:released("jump"))
assert(player:getActiveDevice() == "kbm")
player:keypressed("space", "space", true)
player:keypressed("unbound")
player:update()
assert(not player:pressed("jump") and not player:released("jump"))

-- Holding either binding keeps the action down. Releasing and pressing
-- again within the same frame reports both edges even if still held.
held.space = true
player:keypressed("space")
player:update()
assert(player:pressed("jump") and not player:released("jump") and player:down("jump"))
held["return"] = true
player:keypressed("return")
held.space = false
player:keyreleased("space")
player:update()
assert(player:down("jump") and not player:pressed("jump") and not player:released("jump"))
player:keyreleased("return")
player:keypressed("return")
player:update()
assert(player:down("jump") and player:pressed("jump") and player:released("jump"))
held["return"] = false
player:update()
assert(player:released("jump") and not player:pressed("jump"), "polling recovers a missed release")

-- The OS can report the final keyboard state before the first callback.
-- Releasing Space before pressing Return leaves a real gap in the action.
held.space = true
player:keypressed("space")
player:update()
held.space = false
held["return"] = true
player:keyreleased("space")
player:keypressed("return")
player:update()
assert(player:down("jump") and player:released("jump") and player:pressed("jump"))
held.space = true
player:keypressed("space")
player:update()
held["return"] = false
player:keyreleased("return")
player:update()
assert(player:down("jump") and not player:pressed("jump") and not player:released("jump"))
held.space = false
player:keyreleased("space")
player:update()

-- A physical binding can differ from the logical key. A second direction
-- must not retrigger an already active pair.
player:keypressed("z", "w")
player:keyreleased("z", "w")
player:update()
assert(player:pressed("up") and player:released("up"))
assert(player:pressed("move") and player:released("move") and not player:down("move"))
held.a = true
player:keypressed("a", "q")
player:update()
assert(player:pressed("left") and player:pressed("move"))
player:keypressed("s")
player:keyreleased("s")
player:update()
assert(player:pressed("down") and player:released("down"))
assert(player:down("move") and not player:pressed("move") and not player:released("move"))
held.a = false
player:keyreleased("a", "q")
player:update()
assert(player:released("move") and not player:down("move"))

local pointer = baton.new({ controls = { tap = { "key:x" } }, pointer = true })
local before = positionReads
for _ = 1, 100 do
  pointer:keypressed("x")
  pointer:keyreleased("x")
end
assert(positionReads == before)
pointer:update()
assert(positionReads == before + 1 and pointer:pressed("tap") and pointer:released("tap"))
pointer:update()
assert(not pointer:pressed("tap") and not pointer:released("tap"))

local mixed = baton.new({
  controls = { aim = { "axis:rightx+", "key:d" } },
  joystick = joystick,
})
mixed:update()
assert(mixed:down("aim") and mixed:getActiveDevice() == "joy")
mixed:keypressed("d")
mixed:keyreleased("d")
mixed:update()
assert(mixed:get("aim") == 0.75 and not mixed:pressed("aim") and not mixed:released("aim"))

return true
