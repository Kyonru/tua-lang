local reportPath, shimPath, callbacks = ...
local elapsed = 0
local onSample
local frame = 0
local function present(duration)
  elapsed = elapsed + duration
  return nil, "presented"
end
jit = { version = "LuaJIT fixture", status = function() return false end }
love = {
  getVersion = function() return 11, 5, 0 end,
  timer = { getTime = function() elapsed = elapsed + 0.01; return elapsed end },
  graphics = { present = present },
  update = function() end,
  run = function()
    return function()
      frame = frame + 1
      if frame == 1 then
        for _ = 1, tonumber(callbacks) or 1 do onSample({}, 1, "I") end
        local first, second = love.graphics.present(0.003)
        assert(first == nil and second == "presented")
        love.graphics.present(0.004)
      end
      love.update()
      return frame == 2 or nil
    end
  end,
}
package.preload["jit.profile"] = function()
  return {
    start = function(_, callback) onSample = callback end,
    stop = function() end,
    dumpstack = function() return "@main.lua:9\n[C]:0" end,
  }
end
local shim = assert(loadfile(shimPath))(reportPath, reportPath .. ".stop", 0, { context = { target = "love11-luajit", gcPolicy = "running", benchmark = { workload = "fixture", revision = "test", warmupUpdates = 10, repetitions = 3 } } })
shim.install()
local nextFrame = love.run()
assert(not nextFrame())
assert(nextFrame())
assert(love.graphics.present == present)
