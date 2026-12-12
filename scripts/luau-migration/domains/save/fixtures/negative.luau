--!strict
local Schema = Save.record({
  score = Save.number(0),
  mode = Save.enum({ "ready", "waiting" }, "ready"),
  note = Save.optional(Save.string()),
  entries = Save.array(Save.string(), {}),
})
local shape = Save.shape(Schema)
shape.copy({ score = 1, mode = "invalid", entries = {}, extra = true })
shape.copy({ mode = "ready", entries = {} })
local Profile = Save.contract({
  slot = "bad/path",
  version = 3,
  schema = Schema,
  migration_schemas = {
    [1] = Save.record({ points = Save.number(0) }),
    [2] = Save.record({ points = Save.number(0) }),
  },
  migrations = {
    [1] = function(old)
      old.points = "wrong"
      return { score = old.points, mode = "ready", entries = {} }
    end,
  },
})
Profile:save({ score = false, mode = "ready", entries = {} })
local game = store({ profile = Profile:defaults(), temp = 0 })
Profile:bind(game, {
  select = function(state)
    state.temp = "wrong"
    return { score = "bad", mode = "ready", entries = {} }
  end,
})
return Profile
