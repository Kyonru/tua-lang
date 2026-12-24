-- Read the submitted draw coordinates so a misplaced transform cannot pass
-- simply because hit testing and a layout assertion share the same target.
local game = require("__tua_replay_game")
local board = game.board
local g = love.graphics
local rect, printf = g.rectangle, g.printf
local cards = {}
local resumeY, cellX, cellY, actions
local function setup()
  g.rectangle = function(mode, x, y, w, h, ...)
    if mode == "fill" and w == 268 and h == 46 then
      local _, cy = g.transformPoint(x + w / 2, y + h / 2)
      resumeY = cy
    elseif mode == "fill" and w == 92 and h == 96 then
      local cx, cy = g.transformPoint(x + w / 2, y + h / 2)
      local left, top, width, height = g.getScissor()
      if cx > left and cx < left + width and cy > top and cy < top + height then
        cellX, cellY = cx, cy
      end
    end
    return rect(mode, x, y, w, h, ...)
  end
  g.printf = function(text, x, y, width, ...)
    if width == 152 then
      local cx, cy = g.transformPoint(76, 91)
      cards[text] = { x = cx, y = cy }
    elseif text:find("Envoyer") or text:find("Send to") then
      actions = text
    end
    return printf(text, x, y, width, ...)
  end
end
local function key(ctx, name)
  ctx.key(name, true)
  ctx.key(name, false)
end
local function click(ctx, x, y)
  ctx.pointer(x, y, true)
  ctx.pointer(x, y, false)
end
local function beforeFrame(ctx)
  local frame = ctx.frame
  local id, hover, window, offset, cursor, mark, scroll, sent, message, closing = game.snapshot()
  if window == "pause" and resumeY then
    local _, y = game.layoutPresentation[board.resume].bounds:center()
    assert(math.abs(y - resumeY) < 0.01, "picker follows the presented Resume button")
  end
  if frame == 4 then
    assert(id == 3 and actions == "Send to Wildwood")
    ctx.pointer(cards["North Light"].x, cards["North Light"].y, false)
  elseif frame == 5 then
    local card = cards["North Light"]
    local _, target = board.hand:pose(4)
    assert(hover == 4 and card.y > target + 4)
    assert(board.pick(card.x, card.y) == 4)
    assert(board.pick(card.x, target - 90) ~= 4, "target above the moving card is still empty")
    click(ctx, card.x, card.y)
  elseif frame == 8 then
    assert(id == 4 and actions == "Send to North Light")
    love.window.setMode(820, 600, { vsync = 0, resizable = true, msaa = 4 })
    key(ctx, "l")
  elseif frame == 10 then
    assert(actions == "Envoyer à Phare Nord" and message:find("navires"))
    assert(board.question.bounds.height > 80 and board.note.overflowY == 0)
    assert(board.pick(cards.Moulin.x, cards.Moulin.y) == 5)
    click(ctx, board.hint.bounds:center())
  elseif frame == 12 then
    assert(message:find("phare") and board.question.bounds.height < 80)
    click(ctx, board.book.bounds:center())
  elseif frame == 15 then
    assert(window == "album" and offset < -50 and cellY)
    assert(game.layoutPresentation[board.stamps].clip:contains(cellX, cellY))
    assert(board.stamps:indexAt(cellX, cellY - offset, scroll))
    love.wheelmoved(0, -4)
  elseif frame == 16 then
    assert(scroll == 248)
    local picked = board.stamps:indexAt(cellX, cellY - offset, scroll)
    assert(picked and picked > 8)
    click(ctx, cellX, cellY)
  elseif frame == 17 then
    assert(cursor > 8 and mark == 1)
  elseif frame == 26 then
    assert(offset == 0)
    click(ctx, board.apply.bounds:center())
  elseif frame == 27 then
    assert(mark == cursor and closing)
    click(ctx, board.send.bounds:center())
  elseif frame == 41 then
    assert(window == "" and sent == 0)
    click(ctx, board.send.bounds:center())
  elseif frame == 43 then
    assert(sent == 1)
    key(ctx, "escape")
  elseif frame == 46 then
    assert(window == "pause" and offset < -50)
    local x, y = board.resume.bounds:center()
    assert(math.abs(resumeY - y - offset) < 0.01 and math.abs(y - resumeY) > 46)
    click(ctx, x, resumeY)
  elseif frame == 47 then
    assert(closing)
    key(ctx, "escape")
  elseif frame == 48 then
    assert(not closing and window == "pause")
  elseif frame == 63 then
    key(ctx, "escape")
  elseif frame == 78 then
    assert(window == "")
    key(ctx, "l")
  elseif frame == 79 then
    click(ctx, cards.Snowcap.x, cards.Snowcap.y)
  elseif frame == 80 then
    key(ctx, "return")
  elseif frame == 81 then
    assert(sent == 2)
    click(ctx, cards.Windmill.x, cards.Windmill.y)
  elseif frame == 82 then
    key(ctx, "return")
  elseif frame == 86 then
    assert(sent == 3 and message:find("delivered") and not board.hint.visible)
    key(ctx, "return")
  end
end
local function verify()
  g.rectangle, g.printf = rect, printf
  local _, _, window, _, _, mark, _, sent = game.snapshot()
  assert(window == "" and mark > 8 and sent == 0 and board.hint.visible)
  print(
    "MOONPOST_OK resize, locale, moving cards and panels, stamps, pause reversal, three deliveries"
  )
end
return { setup = setup, beforeFrame = beforeFrame, verify = verify }
