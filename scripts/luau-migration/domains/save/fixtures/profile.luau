--!strict
local Schema = Save.record({
  score = Save.number(0),
  mode = Save.enum({ "ready", "waiting" }, "ready"),
  note = Save.optional(Save.string()),
  entries = Save.array(Save.string(), {}),
})
return Save.contract({
  slot = "profile",
  version = 1,
  schema = Schema,
})
