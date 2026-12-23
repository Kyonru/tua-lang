-- Run from the emitted build. No LÖVE or window required.
local Board = require("board")
local Letters = require("letters")
local Layout = require("tualayout")
local calls = 0
local function measure(width)
  calls = calls + 1
  return math.min(320, width or 320), 84
end
local board = Board.new(measure)
for _, size in ipairs({ { 1100, 720 }, { 820, 600 }, { 1600, 900 }, { 900, 900 } }) do
  local w, h = size[1], size[2]
  assert(board.arrange(w, h, 3, 0))
  local before = calls
  for frame = 1, 60 do
    assert(board.arrange(w, h, 3, 1 / 60))
  end
  assert(calls == before)
  local report = Layout.inspect(board.root, board.screen)
  assert(report.stats.visited == 1 and report.stats.arranged == 0 and report.stats.measured == 0)
  assert(board.title.bounds.width > 250)
  for i, p in ipairs(board.poses) do
    assert(board.pick(p.x, p.y) == i)
    local dx = p.pivotX * math.abs(math.cos(p.angle)) + p.pivotY * math.abs(math.sin(p.angle))
    local dy = p.pivotY * math.abs(math.cos(p.angle)) + p.pivotX * math.abs(math.sin(p.angle))
    assert(p.x >= dx and p.x + dx <= w and p.y + dy <= h)
  end
  board.menu:setVisible(true)
  assert(board.arrange(w, h, 3, 0))
  local x, y = board.menu.bounds:center()
  assert(x == w / 2 and y == h / 2)
  board.menu:setVisible(false)
  board.album:setVisible(true)
  -- Only the scrollable grid is taller than its viewport.
  assert(not board.arrange(w, h, 3, 0))
  local grid = board.stamps
  assert(grid:scrollLimit() == grid.overflowY and grid.overflowY > 0)
  for i = 1, grid.count do
    local offset = grid:reveal(i)
    local cx, cy = grid:cell(i, offset):center()
    assert(grid:indexAt(cx, cy, offset) == i)
  end
  board.album:setVisible(false)
end
Letters.answer(1, 3)
assert(Letters.sent() == 0)
Letters.selectCard()
assert(Letters.read(4):find("lighthouse"))
Letters.language()
assert(Letters.read(4):find("phare"))
Letters.answer(2, 4)
assert(Letters.read(4):find("sœur"))
for _, card in ipairs({ 4, 1, 5 }) do
  Letters.answer(1, card)
end
assert(Letters.sent() == 3)
Letters.answer(1, 1)
assert(Letters.sent() == 0)
Letters.dispose()
print("MOONPOST_BOARD_OK 4 sizes, cached measurements, 48 stamps, 2 locales, replay")
