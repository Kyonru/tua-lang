-- Build examples/framework/night-passage first. Time the emitted presentation
-- update without LÖVE, drawing, input, or the cost of opening a window.
package.path = "examples/framework/night-passage/build/?.lua;" .. package.path
local Layout = require("tualayout")
local Presentation = require("presentation")
local wheel = Layout.arc({ count = 6, radius = 116, itemWidth = 60, itemHeight = 60 })
local ids, cards = {}, {}
for i = 1, 7 do
  ids[i], cards[i] = i, Layout.box()
end
local hand = Layout.fan({
  children = cards,
  itemWidth = 158,
  itemHeight = 234,
  spacing = 112,
  tilt = 0.23,
  curve = 44,
  lift = 44,
  spread = 38,
  height = 322,
})
local root = Layout.column({ children = { wheel, hand } })
local view = Presentation.new(hand, wheel, ids)
local viewport = Layout.rect(0, 0, 1100, 720)
local stats = {}
local function resize(width)
  assert(root:arrange(Layout.rect(0, 0, width, 720, viewport)))
  view.resize()
end
resize(1100)

local function run(mode, count)
  local sum = 0
  for frame = 1, count do
    if mode == "hand" and frame % 12 == 1 then
      hand:setFocus(cards[frame % 24 == 1 and 2 or 4])
      root:arrange(viewport)
      view.retarget()
    elseif mode == "resize" and frame % 12 == 1 then
      resize(frame % 24 == 1 and 840 or 1100)
    end
    view.update(1 / 60)
    local dx = view.offset()
    local x, y, angle = view.pose(2)
    sum = sum + dx + x + y + angle
  end
  assert(sum > 0)
end

local function profile(mode)
  local count = 1200
  local times = {}
  run(mode, count)
  for i = 1, 51 do
    local start = os.clock()
    run(mode, count)
    times[i] = (os.clock() - start) * 1e6 / count
  end
  table.sort(times)
  collectgarbage("collect")
  collectgarbage("stop")
  local before = collectgarbage("count")
  run(mode, count)
  local bytes = (collectgarbage("count") - before) * 1024 / count
  collectgarbage("restart")
  print(("%s  %.3f/%.3f us  %.2f B/tick"):format(mode, times[26], times[49], bytes))
end

if jit then
  jit.off(run)
end
print(jit and jit.version or _VERSION, jit and jit.status() and "JIT on" or "interpreter")
print("51 batches of 1200 ticks, median/p95 CPU per tick, changes every 12 ticks")
profile("idle")
profile("hand")
profile("resize")
for i = 1, 60 do
  view.update(1 / 60)
  assert(root:arrange(viewport, stats))
  assert(stats.arranged == 0 and stats.measured == 0)
end
assert(view.offset() == 0)
for i = 1, #ids do
  local x, y, angle = view.pose(i)
  local tx, ty, target = hand:pose(i)
  assert(x == tx and y == ty and angle == target)
end
view.dispose()
