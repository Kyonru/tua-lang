local Log = require("tualog")
local original_print = print
local lines = {}
_G.print = function(line)
  lines[#lines + 1] = line
end

local ok, err = pcall(function()
  Log.configure({ console = true })
  Log.setLevel("info")
  local combat = Log.scope("combat")
  local other = Log.scope("other")
  assert(not combat.isEnabled("debug"))
  Log.setScopeLevel("combat", "debug")
  assert(combat.isEnabled("debug") and not other.isEnabled("debug"))
  combat.debug("visible")
  other.debug("hidden")
  combat.event(
    "trace",
    "filtered",
    setmetatable({}, {
      __pairs = function()
        error("must not inspect disabled fields")
      end,
    })
  )
  assert(#lines == 1 and lines[1]:match("^%[debug%] %[combat%] visible"))

  local fields = {
    enemy = "ogre",
    health = 17,
    alive = true,
    position = { x = 1.25, y = 2 },
    tags = { "elite", "boss" },
  }
  combat.event("debug", "enemy.spawned", fields)
  assert(lines[2]:match("^%[tua%-log:v1%] {"))
  assert(lines[2]:find('"event":"enemy.spawned"', 1, true))
  assert(lines[2]:find('"health":17', 1, true))
  assert(lines[2]:find('"alive":true', 1, true))
  assert(lines[2]:find('"tags":["elite","boss"]', 1, true))
  assert(lines[2]:match('"source":"[^"]*log_event_test.lua","line":%d+'))
  assert(fields.enemy == "ogre", "logging must not change supplied fields")

  local cycle = {}
  cycle.link = cycle
  combat.event("error", "limited", {
    cycle = cycle,
    unsupported = function() end,
    nonfinite = math.huge,
    text = string.rep("\n", 10000),
    bytes = string.char(255),
  })
  assert(lines[3]:find('"link":null', 1, true))
  assert(lines[3]:find('"unsupported":null', 1, true))
  assert(lines[3]:find('"nonfinite":null', 1, true))
  assert(lines[3]:find('"cycle"', 1, true))
  assert(lines[3]:find('"invalid UTF-8"', 1, true))
  assert(lines[3]:find('"string limit"', 1, true))
  assert(#lines[3] < 16000 and not lines[3]:find("\n", 1, true))

  local huge = {}
  for index = 1, 1000 do
    huge["key" .. index] = string.rep(string.char(1), 1000)
  end
  combat.event("info", "bounded", huge)
  assert(#lines[4] < 16000 and lines[4]:find("limit", 1, true))
  Log.setScopeLevel("combat")
  assert(not combat.isEnabled("debug"), "existing scope inherits after reset")
  assert(not pcall(Log.setScopeLevel, "combat", "invalid"))
  assert(not pcall(combat.event, "invalid", "event"))
  assert(not pcall(combat.event, "info", "invalid\nname"))

  Log.configure({ console = false })
  assert(not combat.isEnabled("error"))
  combat.event("error", "disabled", {})
  assert(#lines == 4)
end)

Log.configure({ console = true })
Log.setScopeLevel("combat")
Log.setLevel("debug")
_G.print = original_print
assert(ok, tostring(err))
