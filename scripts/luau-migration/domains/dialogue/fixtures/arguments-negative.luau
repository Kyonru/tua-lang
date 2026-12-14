local source = { entry = "start", nodes = { start = { kind = "end" } } }
Dialogue.new(source, { args = { name = {} } })
local bad = { args = { name = {} } }
local newPlayer = Dialogue.new
newPlayer(source, bad)
local factory = require("factory")
newPlayer(source, factory.bad())
Dialogue.new(source, { args = { [1] = "numeric key" } })
local context = Dialogue.context({
  facts = Save.shape(Save.record({ score = Save.number(0) })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
local contextual = { context = context, entry = "start", nodes = { start = { kind = "end" } } }
context.new(contextual, { score = 1 }, { args = { name = {} } })
Dialogue.new(source, { args = { name = nil } })
local events = Dialogue.events({ reward = Save.shape(Save.record({ coins = Save.number(0) })) })
local eventDoc = { events = events, entry = "start", nodes = { start = { kind = "end" } } }
events.new(eventDoc, { args = { name = {} } })
local actions = Dialogue.actions({
  purchase = {
    payload = Save.shape(Save.record({ item = Save.string("") })),
    effect = "presentation",
  },
})
local actionDoc = { actions = actions, entry = "start", nodes = { start = { kind = "end" } } }
actions.new(actionDoc, { args = { name = {} } })
