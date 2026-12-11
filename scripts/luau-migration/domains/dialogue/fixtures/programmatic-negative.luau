local plain = Dialogue.new({
  entry = "line",
  nodes = {
    line = {
      kind = "line",
      text = "Hello",
      next = "@end",
      events = {
        { anchor = "shown", delay = 0, name = "plain", payload = { value = 2 } },
      },
    },
    ["@end"] = { kind = "end" },
  },
})
local events = Dialogue.events({ award = Save.shape(Save.record({ score = Save.number(0) })) })
local player = events.new({
  events = events,
  entry = "line",
  schemaVersion = 5,
  documentId = "game",
  nodes = {
    line = {
      kind = "line",
      text = "Hello",
      next = "@end",
      events = {
        {
          id = "game.award",
          kind = "award",
          anchor = "shown",
          delay = 0,
          name = "award",
          payload = { score = "bad" },
        },
      },
    },
    ["@end"] = { kind = "end" },
  },
})
return plain, player
