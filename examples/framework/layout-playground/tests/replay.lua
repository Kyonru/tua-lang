-- Drive the same keyboard and pointer actions as an interactive session.
local game = require("__tua_replay_game")
local function tap(ctx, key)
  ctx.key(key, true)
  ctx.key(key, false)
end
local function click(ctx, x, y)
  ctx.pointer(x, y, true)
  ctx.pointer(x, y, false)
end

local function beforeFrame(ctx)
  local frame = ctx.frame
  local report, selected, width, clipped = game.snapshot()
  if frame == 10 then
    local details = report.entries[selected]
    assert(selected == 3 and details.width.minimum == 260 and details.width.available == 196)
    assert(not report.fits and report.entries[1].overflowX == 64)
    assert(report.stats.measured == 0 and report.stats.arranged == 0)
    tap(ctx, "c")
  elseif frame == 13 then
    assert(clipped and report.entries[1].overflowX == 64)
    click(ctx, report.entries[2].bounds:center())
  elseif frame == 15 then
    assert(selected == 2)
    local label = report.entries[3].bounds
    click(ctx, label.x + 230, label.y + 40)
  elseif frame == 16 then
    assert(selected == 2, "clipped part must not be selectable")
    tap(ctx, "c")
    tap(ctx, "tab")
    tap(ctx, "space")
  elseif frame == 17 then
    assert(not clipped and selected == 3 and report.fits)
    assert(report.entries[3].bounds.width == 348 and width > 260 and width < 348)
  elseif frame == 35 then
    assert(width == 348)
    tap(ctx, "r")
  elseif frame == 36 then
    assert(report.stats.measured == 3 and report.entries[2].arranged)
    tap(ctx, "d")
  elseif frame == 38 then
    assert(report == nil)
    tap(ctx, "d")
  elseif frame == 39 then
    assert(report.fits)
    local x, y = game.bar:center()
    ctx.pointer(x, y, true)
  elseif frame == 40 then
    assert(report.entries[1].bounds.width == 440)
    ctx.pointer(game.bar.x, game.bar.y + 13, true)
  elseif frame == 41 then
    assert(report.entries[1].overflowX == 112)
    ctx.pointer(game.bar.x, game.bar.y + 13, false)
  elseif frame == 42 then
    love.window.setMode(960, 600, { vsync = 0, msaa = 4, resizable = true })
    tap(ctx, "right")
  elseif frame == 43 then
    assert(report.entries[1].bounds.width == 328)
    click(ctx, 704, 108)
  elseif frame == 44 then
    assert(selected == 1, "pick parent through the tree")
    tap(ctx, "left")
  end
end
local function verify()
  local report, selected, width = game.snapshot()
  assert(report.entries[1].overflowX == 112 and selected == 1 and width == 260)
  print("LAYOUT_INSPECT_OK overflow, clip, selection, animation, invalidation, toggle, resize")
end
return { beforeFrame = beforeFrame, verify = verify }
