-- Run from the checkout root. Time geometry only, without a graphics host.
package.path = "vendor/runtime/?.lua;" .. package.path
local Layout = require("tualayout")
local area = Layout.rect(30, 94, 648, 510)
local samples, batch = 51, 500
local function build(count)
  local grid = Layout.grid({ count = count, cellWidth = 84, cellHeight = 86, gap = 10 })
  grid:arrange(area)
  return grid
end

local function storage(count)
  local grids = {}
  collectgarbage("collect")
  local base = collectgarbage("count")
  for i = 1, 128 do
    grids[i] = build(count)
  end
  collectgarbage("collect")
  return (collectgarbage("count") - base) / #grids
end

local function profile(count)
  local retained = storage(count)
  local grid = build(count)
  local slot = Layout.rect(0, 0, 0, 0)
  local limit = grid:scrollLimit()
  local function scroll(i)
    local offset = math.floor(i * 0.61803398875 % 1 * limit)
    local first, last = grid:visibleRange(offset)
    local total = 0
    for index = first, last do
      grid:cell(index, offset, slot)
      total = total + slot.x + slot.y
    end
    local index = grid:indexAt(253, 213, offset)
    return total + (index or 0), last - first + 1
  end
  local function run(n)
    local checksum, most = 0, 0
    for i = 1, n do
      local sum, visible = scroll(i)
      checksum = checksum + sum
      most = math.max(visible, most)
    end
    assert(checksum > 0 and most <= 49)
    return most
  end
  if jit then
    jit.off(run)
  end
  run(200)
  local times = {}
  for i = 1, samples do
    local start = os.clock()
    run(batch)
    times[i] = (os.clock() - start) * 1e6 / batch
  end
  table.sort(times)
  collectgarbage("collect")
  collectgarbage("stop")
  local before = collectgarbage("count")
  local most = run(batch)
  local bytes = (collectgarbage("count") - before) * 1024 / batch
  collectgarbage("restart")
  print(
    ("%8d items  max %d visible  %.3f/%.3f us  %.2f KiB retained  %.2f B/scroll"):format(
      count,
      most,
      times[26],
      times[49],
      retained,
      bytes
    )
  )
end

print(jit and jit.version or _VERSION, jit and jit.status() and "JIT on" or "interpreter")
print("51 batches of 500 scrolls, median/p95 CPU time")
build(100)
for _, count in ipairs({ 100, 10000, 1000000 }) do
  profile(count)
end
