-- Run in the emitted build with Lua. Forward a virtual D-pad's tap
-- between frames, just like the mouse and keyboard events.
local function up()
  return false
end
local pad = { isGamepadDown = up }
local x, y = 0, 0
love = {
  graphics = {
    getDimensions = function()
      return 1024, 660
    end,
  },
  joystick = {
    getJoysticks = function()
      return { pad }
    end,
  },
  keyboard = { isDown = up },
  mouse = {
    isDown = up,
    getPosition = function()
      return x, y
    end,
  },
}
package.loaded.stones = { dispose = function() end }
local game = require("main")
love.load()
local function tick(expected)
  love.update(1 / 60)
  assert(game.snapshot() == expected, "expected slot " .. expected .. ", got " .. game.snapshot())
end
local function tap(button, expected)
  love.gamepadpressed(pad, button)
  love.gamepadreleased(pad, button)
  tick(expected)
end
tick(3)
tap("dpdown", 10)
x, y = game.grid:cell(7):center()
love.mousepressed(x, y, 1)
love.mousereleased(x, y, 1)
tick(7)
tap("dpright", 7)
love.keypressed("down", "down", false)
love.keyreleased("down", "down")
tick(14)
tap("dpleft", 13)
love.keypressed("end", "end", false)
love.keyreleased("end", "end")
tick(10000)
tap("dpup", 9993)
tap("dpright", 9994)
tap("dpdown", 10000)
tap("dpdown", 10000)
love.quit()
assert(love.gamepadpressed == nil)
print("INVENTORY_INPUT_OK D-pad, pointer, keyboard, row edge and sparse last row")
