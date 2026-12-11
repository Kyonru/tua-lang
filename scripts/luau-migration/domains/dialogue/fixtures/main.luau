local events = Dialogue.events({
  reward = Save.shape(
    Save.record({ coins = Save.number(0), item = Save.record({ id = Save.string("") }) })
  ),
  portrait = Save.shape(Save.record({ expression = Save.string("") })),
})
local actions = Dialogue.actions({
  purchase = {
    payload = Save.shape(Save.record({ item = Save.string("") })),
    effect = "consequential",
  },
})
local context = Dialogue.context({
  events = events,
  actions = actions,
  facts = Save.shape(
    Save.record({ player = Save.record({ name = Save.string(""), coins = Save.number(0) }) })
  ),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
type Document = {
  read entry: string,
  read nodes: { [string]: DialogueNode },
  read context: typeof(context),
  read actions: typeof(actions),
  read events: typeof(events),
}
local document: Document = {
  entry = "start",
  nodes = {
    start = { kind = "end" },
  },
  context = context,
  events = events,
  actions = actions,
}
local player = context.new(document, { player = { name = "Ada", coins = 4 } }, {
  handlers = {
    purchase = function(payload, request)
      local item: string = payload.item
      local id: string = request.actionId
      return item == "shell"
    end,
  },
})
player:start()
local facts = player:getContext()
local name: string = facts.player.name
player:updateContext({ player = { name = "Ada", coins = 8 } })
local locals = player:getLocals()
local visits: number = locals.visits
player:setLocals({ visits = 2 })
local checkpoint = player:checkpoint()
local saved: number = checkpoint.locals.visits
player:restore(checkpoint)
for _, event in ipairs(player:update(0, false)) do
  local reward = events.read.reward(event)
  if reward then
    local coins: number = reward.coins
    local item: string = reward.item.id
  end
  if event.kind == "portrait" then
    local expression: string = event.payload.expression
  end
end
return name, visits, saved
