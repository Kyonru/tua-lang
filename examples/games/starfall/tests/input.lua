-- Press and release before the next poll. The game should start once.
local player = require("player")
local controls = player.controls
local pad = {
  isGamepadDown = function()
    return false
  end,
  getGamepadAxis = function()
    return 0
  end,
}

local function setup()
  controls.config.joystick = pad
end

local function beforeFrame(context)
  if context.frame == 1 then
    context.pointer(320, 240, true)
    context.pointer(320, 240, false)
  elseif context.frame == 2 then
    love.gamepadpressed(pad, "a")
    love.gamepadreleased(pad, "a")
  elseif context.frame == 3 then
    context.key("return", true)
    context.key("return", false)
    love.wheelmoved(-0.25, 0.5)
    love.wheelmoved(0, 1)
  elseif context.frame == 4 then
    context.key("d", true)
  end
end

local function afterFrame(context)
  local tap = context.frame <= 3
  assert(controls:pressed("start") == tap and controls:released("start") == tap)
  assert(not controls:down("start"))
  local x, y = controls:wheelDelta()
  if context.frame == 3 then
    assert(x == -0.25 and y == 1.5)
  else
    assert(x == 0 and y == 0)
  end
  if context.frame == 2 then
    assert(player.time > 0, "the one-frame click must start the game")
  end
end

local function verify()
  assert(player.vx > 0, "continuous movement still uses polling")
  print("STARFALL_INPUT_OK click, gamepad, keyboard, wheel and held movement")
end

return { setup = setup, beforeFrame = beforeFrame, afterFrame = afterFrame, verify = verify }
