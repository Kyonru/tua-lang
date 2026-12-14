return Save.record({
  score = Save.number(0),
  mode = Save.enum({ "ready", "waiting" }, "ready"),
  note = Save.optional(Save.string()),
  entries = Save.array(Save.record({ id = Save.string(), count = Save.number() }), {}),
})
