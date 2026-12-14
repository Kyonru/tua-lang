local context = Dialogue.context({
  facts = Save.shape(Save.record({ name = Save.string("") })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
local document: { read entry: string, read nodes: { [string]: DialogueNode }, read context: typeof(context) } =
  {
    entry = "start",
    nodes = { start = { kind = "end" } },
    context = context,
  }
local player = context.new(document, { name = 2 })
local facts = player:getContext()
facts.name = "bad"
local locals = player:getLocals()
local wrong: string = locals.visits
player:setLocals({ visits = "bad" })
local plain = Dialogue.new(document)
local invalid = Dialogue.actions({
  bad = { payload = Save.shape(Save.record({ amount = Save.number(0) })), effect = "wrong" },
})
return wrong
