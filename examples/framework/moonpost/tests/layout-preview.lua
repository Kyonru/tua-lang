-- This test lives outside src. One fresh LÖVE process per variant.
return function(case, loadGame)
  -- The first update polls physical input even in a hidden window. Keep
  -- hover, shortcuts and controller focus out of the reference frame.
  local function released()
    return false
  end
  love.mouse.getPosition = function()
    return -1, -1
  end
  love.mouse.isDown = released
  love.keyboard.isDown = released
  love.keyboard.isScancodeDown = released
  love.joystick.getJoysticks = function()
    return {}
  end
  local letters = require("letters")
  if case.locale == "fr" then
    letters.language()
  end
  local newFont = love.graphics.newFont
  love.graphics.newFont = function(file, size)
    if file == "fonts/lora.ttf" and size == 22 then
      size = math.floor(size * case.fontScale + 0.5)
    end
    return newFont(file, size)
  end
  local game = loadGame()
  love.graphics.newFont = newFont
  local board = game.board
  return game, board.root, {
    [board.root] = "screen",
    [board.note] = "note",
    [board.question] = "question",
    [board.send] = "send",
    [board.hint] = "hint",
    [board.hand] = "hand",
  }
end
