-- This test lives outside src. One fresh LÖVE process per variant.
return function(case, loadGame)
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
