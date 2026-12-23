-- Run from the repository root. Keep the loop interpreted so the JIT
-- cannot hoist or discard repeated inspections of the same cached layout.
package.path = "vendor/runtime/?.lua;" .. package.path
local Layout = require("tualayout")
local children = {}
for i = 1, 1000 do
  children[i] = Layout.box({ width = 32, height = 28 })
end
local root = Layout.wrap({ gap = 4, children = children })
local viewport = Layout.rect(0, 0, 720, 1600)
assert(root:arrange(viewport))

local function run(count, inspect)
  for i = 1, count do
    if inspect then
      local frame = Layout.inspect(root, viewport)
      assert(frame.stats.visited == 1 and #frame.entries == 1001)
    else
      assert(root:arrange(viewport))
    end
  end
end
if jit then
  jit.off(run)
end

local function profile(label, count, inspect)
  run(100, inspect)
  local times, bytes = {}, {}
  for i = 1, 31 do
    collectgarbage("collect")
    collectgarbage("stop")
    local before = collectgarbage("count")
    local start = os.clock()
    run(count, inspect)
    local elapsed = os.clock() - start
    local growth = collectgarbage("count") - before
    collectgarbage("restart")
    times[i] = elapsed * 1e6 / count
    bytes[i] = growth * 1024 / count
  end
  table.sort(times)
  table.sort(bytes)
  print(string.format("%s  %.3f/%.3f us  %.2f B/pass", label, times[16], times[30], bytes[16]))
end

print(jit and jit.version or _VERSION, "31 batches, median/p95 CPU, median Lua heap growth")
profile("cached", 100000, false)
profile("inspect", 8, true)
profile("cached after inspect", 100000, false)
