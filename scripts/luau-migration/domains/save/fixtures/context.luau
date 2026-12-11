--!strict
local Profile = Save.contract({
  slot = "profile",
  version = 3,
  migrations = {
    [1] = function(old)
      local points: number = old.points
      return { score = points, mode = "ready", entries = {} }
    end,
    [2] = function(old)
      return { score = old.score or 0, mode = "waiting", entries = {} }
    end,
  },
  schema = Save.record({
    score = Save.number(0),
    mode = Save.enum({ "ready", "waiting" }, "ready"),
    entries = Save.array(Save.string(), {}),
  }),
  migration_schemas = {
    [1] = Save.record({ points = Save.number(0) }),
  },
})
local game = store({ profile = Profile:defaults(), temp = 0, display = "x" })
local binding = Profile:bind(game, {
  select = function(state)
    state.temp += 1
    return state.profile
  end,
})
local ok, issue = binding:update(0.1)
if issue then
  print(issue.code)
end
return ok, Profile:defaults().mode
