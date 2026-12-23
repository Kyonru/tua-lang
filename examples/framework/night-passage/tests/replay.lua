local game = require("__tua_replay_game")
local hand, wheel, view = game.hand, game.wheel, game.view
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
  love.graphics.captureScreenshot(function(data)
    local x, y = view.pose(5)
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
  elseif frame == 5 then
    expect(2, 2, 5, false)
    local _, y, angle = view.pose(2)
    local _, goal = hand:pose(2)
    local _, rest = hand:pose(2, true)
    assert(y > goal and y < rest and angle < 0)
  elseif frame >= 6 and frame <= 25 then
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
  elseif frame == 37 then
    local _, y = view.pose(6)
    local _, goal = hand:pose(6)
    local _, rest = hand:pose(6, true)
    assert(y > rest - 70 and y < goal, "release must start at the pointer")
  elseif frame == 39 then
    expect(2, 6, 3, false)
    tap(ctx, "a")
  elseif frame == 40 then
    local x = view.pose(5)
    assert(x > hand:pose(5) and x < hand:pose(6, true), "card must cross to slot five")
  elseif frame == 42 then
    expect(2, 5, 3, false)
    tap(ctx, "e")
  elseif frame == 45 then
    expect(2, 5, 4, false)
    tap(ctx, "right")
  elseif frame == 48 then
    expect(6, 6, 6, false)
    tap(ctx, "left")
  elseif frame == 50 or frame == 68 then
    checkPrint()
  elseif frame == 51 then
    expect(2, 5, 4, false)
    love.window.setMode(720, 680, { vsync = 0, resizable = true, msaa = 4 })
  elseif frame == 52 then
    local dx, dy = view.offset()
    assert(dx > 100 and dx < 190 and dy > 0 and dy < 20)
    -- Sector two is still on the right of the wheel's destination.
    local x, y = wheel:pose(2)
    ctx.pointer(x + dx, y + dy, true)
    ctx.pointer(x + dx, y + dy, false)
  elseif frame == 53 then
    expect(2, 5, 2, false)
  elseif frame == 54 then
    -- Three 30 Hz updates put the 0.2 s slide at its halfway time.
    local dx = view.offset()
    assert(math.abs(dx - 47.5) < 0.001)
    love.window.setMode(1100, 720, { vsync = 0, resizable = true, msaa = 4 })
  elseif frame == 55 then
    local dx = view.offset()
    assert(dx < -90 and dx > -142.5, "reversal restarted from an endpoint")
  elseif frame == 62 then
    assert(view.offset() == 0)
    tap(ctx, "e")
  elseif frame == 63 then
    tap(ctx, "e")
  elseif frame == 65 then
    love.window.setMode(720, 680, { vsync = 0, resizable = true, msaa = 4 })
  elseif frame == 66 then
    -- The selected print is moving. Its right side lies beyond the final hand.
    local x, y = view.pose(5)
    assert(x > hand:pose(5) + 100)
    ctx.pointer(x + 36, y, false)
  elseif frame == 67 then
    expect(2, 5, 4, false)
  elseif frame == 88 then
    expect(2, 5, 4, false)
    local first = hand:pose(1)
    local last = hand:pose(7)
    assert(first > 100 and last < 620)
    local x, y = hand:pose(1)
    ctx.pointer(x + 60, y, false)
  elseif frame == 92 then
    -- Three cards overlap here. The third slot was drawn last.
    expect(4, 3, 1, false)
    local x, y = hand:pose(7)
    ctx.pointer(x + 28, y, false)
  elseif frame == 96 then
    expect(7, 7, 3, false)
    tap(ctx, "d")
  elseif frame == 99 then
    expect(7, 7, 3, false)
    local x, y = hand:pose(1)
    ctx.pointer(x - 35, y, false)
  elseif frame == 102 then
    expect(1, 1, 3, false)
    local x, y = wheel.bounds:center()
    ctx.pointer(x, y, true)
    ctx.pointer(x, y, false)
  elseif frame == 104 then
    expect(1, 1, 3, false)
  elseif frame >= 105 and frame <= 116 then
    local slot = math.floor((frame - 105) / 2) + 1
    if frame % 2 == 1 then
      local x, y = wheel:pose(slot)
      ctx.pointer(x, y, true)
      ctx.pointer(x, y, false)
    else
      expect(1, 1, slot, false)
    end
  elseif frame == 118 then
    tap(ctx, "e")
  end
end
local function verify()
  assert(printsChecked == 2)
  for i = 1, hand.count do
    local x, y, angle = view.pose(i)
    local tx, ty, target = hand:pose(i)
    assert(math.abs(x - tx) + math.abs(y - ty) + math.abs(angle - target) < 0.001)
  end
  expect(1, 1, 1, false)
  print("NIGHT_PASSAGE_OK hover, drag, identity, moving targets, reversal, resize, overlap, wheel")
end
return { beforeFrame = beforeFrame, verify = verify }
