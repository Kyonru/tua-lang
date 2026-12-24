-- Compare identical edits, with the collector stopped during each batch.
package.path = "vendor/runtime/?.lua;" .. package.path
local Layout = require("tualayout")
local function run(partial)
  local icon = Layout.box({ width = 32, height = 40 })
  local calls = 0
  local label = Layout.box({
    width = Layout.fit,
    measure = function()
      calls = calls + 1
      return 64, 16
    end,
  })
  local bar = Layout.row({ gap = 12, children = { icon, label } })
  local area = Layout.rect(0, 0, 360, 90)
  local stats = {}
  local function update(i)
    local width = 32 + i % 2
    if partial then
      icon:setWidth(width)
    else
      icon:setConstraints({ width = width, height = 40 })
    end
    assert(bar:arrange(area, stats))
    assert(icon.bounds.height == 40 and label.bounds.x == width + 12)
    return stats.measured
  end
  for i = 1, 200 do
    update(i)
  end
  local baseline = calls
  collectgarbage("collect")
  collectgarbage("stop")
  local start, measurements = collectgarbage("count"), 0
  for i = 1, 10000 do
    measurements = measurements + update(i)
  end
  local delta = collectgarbage("count") - start
  collectgarbage("restart")
  assert(calls == baseline)
  assert(update(10000) == 0)
  print(partial and "partial" or "replacement", measurements, "visits", delta, "KiB heap growth")
  return measurements
end
assert(run(false) == run(true))

local grid = Layout.grid({ count = 5, cellWidth = 20, cellHeight = 20 })
local area = Layout.rect(0, 0, 62, 60)
grid:arrange(area)
assert(grid.columns == 3)
grid:setGap(4)
grid:setPadding(2)
grid:arrange(area)
assert(grid.columns == 2 and grid:cell(2).x == 26)
assert(not pcall(grid.setWidth, grid, 10, 20))
assert(not pcall(grid.setPadding, grid, { top = -1 }))
local stats = {}
grid:arrange(area, stats)
assert(stats.measured == 0)
