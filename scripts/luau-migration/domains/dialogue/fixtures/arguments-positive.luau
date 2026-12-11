local source = { entry = "start", nodes = { start = { kind = "end" } } }
local args = { name = "Ada", coins = 3, ready = true }
local options = { args = args }
Dialogue.new(source, options)
local factory = require("factory")
Dialogue.new(source, factory.options())
Dialogue.new(source, { args = { name = "Bea", count = 2, active = false } })
Dialogue.new(source, {})
Dialogue.new(source)
local context = Dialogue.context({
  facts = Save.shape(Save.record({ score = Save.number(0) })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
local contextual = { context = context, entry = "start", nodes = { start = { kind = "end" } } }
context.new(contextual, { score = 1 }, { args = { name = "Ada" } })
do
  local Dialogue = {
    new = function(document, options)
      return options
    end,
  }
  local untouched = Dialogue.new(source, { args = { arbitrary = {} } })
  assert(untouched.args.arbitrary ~= nil)
end
Dialogue.new(source, { args = nil })
local events = Dialogue.events({ reward = Save.shape(Save.record({ coins = Save.number(0) })) })
local eventDoc = { events = events, entry = "start", nodes = { start = { kind = "end" } } }
events.new(eventDoc, { args = { ready = false } })
local actions = Dialogue.actions({
  purchase = {
    payload = Save.shape(Save.record({ item = Save.string("") })),
    effect = "presentation",
  },
})
local actionDoc = { actions = actions, entry = "start", nodes = { start = { kind = "end" } } }
actions.new(actionDoc, { args = { name = "Ada" } })
