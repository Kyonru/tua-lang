local events = Dialogue.events({
  notice = Save.shape(Save.record({ tokens = Save.string("") })),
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
  facts = Save.shape(Save.record({
    allowed = Save.boolean(false),
    nickname = Save.optional(Save.string("")),
    player = Save.record({ gold = Save.number(0) }),
  })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
return { context = context, events = events, actions = actions }
