local game = require("__tua_replay_game")
local hand, wheel = game.hand, game.wheel
local function expect(id, index, power, held)
  local a, b, c, d = game.snapshot()
  assert(
    id == a and index == b and power == c and held == d,
    table.concat({ a, b, c, tostring(d) }, ", ")
  )
end
local function tap(ctx, key)
  ctx.key(key, true)
  ctx.key(key, false)
end
-- setMode clears canvas pixels. A missing face still has its gold backing,
-- so compare the printed sky and foreground on both sides of the resize.
local printsChecked = 0
local function checkPrint()
  local x, y = hand:pose(5)
  love.graphics.captureScreenshot(function(data)
    local sky = data:getPixel(math.floor(x + 42), math.floor(y - 78))
    local forest = data:getPixel(math.floor(x + 42), math.floor(y + 62))
    assert(sky - forest > 0.3, "lost the selected card artwork")
    printsChecked = printsChecked + 1
  end)
end

local function beforeFrame(ctx)
  local frame = ctx.frame
  if frame == 4 then
    expect(4, 4, 1, false)
    local x, y = hand:pose(2)
    ctx.pointer(x, y + 92, false)
  elseif frame >= 5 and frame <= 25 then
    -- Lifting the card takes its lower edge past the stationary pointer.
    expect(2, 2, 5, false)
  elseif frame == 26 then
    local x, y = wheel:pose(3)
    ctx.pointer(x, y, true)
    ctx.pointer(x, y, false)
  elseif frame == 29 then
    expect(2, 2, 3, false)
    local x, y = hand:pose(2)
    ctx.pointer(x, y, true)
  elseif frame == 32 then
    expect(2, 2, 3, true)
    local x, y = hand:pose(6, true)
    ctx.pointer(x, y - 70, true)
  elseif frame == 36 then
    expect(2, 6, 3, true)
    local x, y = hand:pose(6, true)
    ctx.pointer(x, y - 70, false)
  elseif frame == 39 then
    expect(2, 6, 3, false)
    tap(ctx, "a")
  elseif frame == 42 then
    expect(2, 5, 3, false)
    tap(ctx, "e")
  elseif frame == 45 then
    expect(2, 5, 4, false)
    tap(ctx, "right")
  elseif frame == 48 then
    expect(6, 6, 6, false)
    tap(ctx, "left")
  elseif frame == 50 or frame == 54 then
    checkPrint()
  elseif frame == 51 then
    expect(2, 5, 4, false)
    love.window.setMode(720, 680, { vsync = 0, resizable = true, msaa = 4 })
  elseif frame == 56 then
    expect(2, 5, 4, false)
    local first = hand:pose(1)
    local last = hand:pose(7)
    assert(first > 100 and last < 620)
    local x, y = hand:pose(1)
    ctx.pointer(x + 60, y, false)
  elseif frame == 60 then
    -- Three cards overlap here. The third slot was drawn last.
    expect(4, 3, 1, false)
    local x, y = hand:pose(7)
    ctx.pointer(x + 28, y, false)
  elseif frame == 64 then
    expect(7, 7, 3, false)
    tap(ctx, "d")
  elseif frame == 67 then
    expect(7, 7, 3, false)
    local x, y = hand:pose(1)
    ctx.pointer(x - 35, y, false)
  elseif frame == 70 then
    expect(1, 1, 3, false)
    local x, y = wheel.bounds:center()
    ctx.pointer(x, y, true)
    ctx.pointer(x, y, false)
  elseif frame == 72 then
    expect(1, 1, 3, false)
  elseif frame >= 73 and frame <= 84 then
    local slot = math.floor((frame - 73) / 2) + 1
    if frame % 2 == 1 then
      local x, y = wheel:pose(slot)
      ctx.pointer(x, y, true)
      ctx.pointer(x, y, false)
    else
      expect(1, 1, slot, false)
    end
  elseif frame == 86 then
    tap(ctx, "e")
  end
end
local function verify()
  assert(printsChecked == 2)
  expect(1, 1, 1, false)
  print(
    "NIGHT_PASSAGE_OK stationary hover, all wheel sectors, drag, identity, keys, resize, overlap"
  )
end
return { beforeFrame = beforeFrame, verify = verify }
