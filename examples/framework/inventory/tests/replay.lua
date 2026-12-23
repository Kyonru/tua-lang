local game = require("__tua_replay_game")
local grid = game.grid
local function tap(ctx, key)
  ctx.key(key, true)
  ctx.key(key, false)
end

local function beforeFrame(ctx)
  local frame = ctx.frame
  if frame == 5 then
    assert(grid.columns == 7)
    local selected, scroll, drawn = game.snapshot()
    assert(selected == 3 and scroll == 0 and drawn == 42)
    love.wheelmoved(0, -1)
  elseif frame == 9 then
    local _, scroll = game.snapshot()
    assert(scroll == 48)
    local x, y = grid:cell(10, scroll):center()
    ctx.pointer(x, y, true)
    ctx.pointer(x, y, false)
  elseif frame == 12 then
    local selected, scroll = game.snapshot()
    assert(selected == 10)
    local slot = grid:cell(10, scroll)
    ctx.pointer(slot.x + slot.width + 2, slot.y + 12, true)
    ctx.pointer(slot.x + slot.width + 2, slot.y + 12, false)
  elseif frame == 15 then
    assert(game.snapshot() == 10, "gap changed selection")
    tap(ctx, "end")
  elseif frame == 21 then
    local selected, scroll = game.snapshot()
    assert(selected == 10000 and scroll == grid:scrollLimit())
    local x, y = grid:cell(selected, scroll):center()
    assert(grid:indexAt(x, y, scroll) == selected)
    assert(grid:indexAt(x + 94, y, scroll) == nil)
    love.wheelmoved(0, 4)
  elseif frame == 23 then
    local selected, scroll = game.snapshot()
    assert(selected == 10000 and scroll < grid:scrollLimit())
    tap(ctx, "end")
  elseif frame == 26 then
    local _, scroll = game.snapshot()
    assert(scroll == grid:scrollLimit(), "End must reveal the already selected last item")
  elseif frame == 27 then
    love.window.setMode(720, 480, { vsync = 0, resizable = true, msaa = 4 })
  elseif frame == 34 then
    local selected, scroll, drawn = game.snapshot()
    assert(grid.columns == 4 and selected == 10000 and drawn == 16)
    assert(scroll == grid:scrollLimit())
    tap(ctx, "up")
  elseif frame == 41 then
    assert(game.snapshot() == 9996)
    tap(ctx, "home")
  elseif frame == 44 then
    love.wheelmoved(0, -4)
  elseif frame == 47 then
    local selected, scroll = game.snapshot()
    assert(selected == 1 and scroll > 0)
    tap(ctx, "home")
  elseif frame == 50 then
    local _, scroll = game.snapshot()
    assert(scroll == 0, "Home must reveal the already selected first item")
  elseif frame == 52 then
    love.window.setMode(1120, 720, { vsync = 0, resizable = true, msaa = 4 })
  end
end

local function verify()
  local selected, scroll, drawn = game.snapshot()
  assert(grid.columns == 8 and selected == 1 and scroll == 0 and drawn == 48)
  print("INVENTORY_OK 10000 items, click, gap, wheel, focus, sparse last row and resize")
end
return { beforeFrame = beforeFrame, verify = verify }
