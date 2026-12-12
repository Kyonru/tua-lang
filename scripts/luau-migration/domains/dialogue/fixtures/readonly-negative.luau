local context = Dialogue.context({
  facts = Save.shape(
    Save.record({ items = Save.array(Save.record({ name = Save.string("") }), {}) })
  ),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
local document: { read entry: string, read nodes: { [string]: DialogueNode }, read context: typeof(context) } =
  {
    entry = "start",
    nodes = { start = { kind = "end" } },
    context = context,
  }
local player = context.new(document, { items = { { name = "good" } } })
local facts = player:getContext()
local name: string = facts.items[1].name
facts.items[1] = { name = "new" }
facts.items[1].name = "new"
table.insert(facts.items, { name = "insert" })
local insert = table.insert
insert(facts.items, { name = "alias" })
player:updateContext({ items = { { name = "ok", extra = true } } })
player:setLocals({ visits = 1, extra = false })
return name
