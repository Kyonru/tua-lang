local context = Dialogue.context({
  facts = Save.shape(Save.record({
    nickname = Save.optional(Save.string()),
    player = Save.record({ coins = Save.number(0) }),
  })),
  locals = Save.shape(Save.record({ visits = Save.number(0) })),
})
local facts = { player = { coins = 1 } }
local options = { checkpointVersion = "v1" }
local player = context.new({
  context = context,
  entry = "start",
  nodes = { start = { kind = "end" } },
}, facts, options)
player:updateContext(facts)
local saved = player:checkpoint()
local contract = Save.contract({
  slot = "view",
  version = 1,
  schema = Save.record({
    checkpoint = Save.record({
      version = Save.number(2),
      documentId = Save.string(""),
      contentVersion = Save.string(""),
      graph = Save.string(""),
      nodeId = Save.string(""),
      state = Save.enum({ "awaiting_advance", "awaiting_choice", "waiting" }, "awaiting_advance"),
      elapsed = Save.number(0),
      revealedElapsed = Save.optional(Save.number()),
      revealedAt = Save.optional(Save.number()),
      suspended = Save.boolean(false),
      locale = Save.optional(Save.string()),
      fired = Save.array(Save.number(0), {}),
      locals = Save.record({ visits = Save.number(0) }),
    }),
  }),
})
contract:save({ checkpoint = saved })
local reveal = Dialogue.reveal()
reveal:present(player:snapshot())
type Backend = {
  mkdir: (string) -> boolean,
  info: (string) -> { size: number }?,
  read: (string) -> string?,
  write: (string, string) -> boolean,
  remove: (string) -> boolean,
  hash: (string) -> string,
}
local function open(backend: Backend?)
  return Save.contract({
    slot = "b",
    version = 1,
    schema = Save.record({ x = Save.number(1) }),
    backend = backend,
  })
end
type End = { kind: "end" }
type Line = { kind: "line", text: string, next: string }
type Scene = { entry: string, nodes: { [string]: End | Line } }
local source: Scene = {
  entry = "start",
  nodes = { start = { kind = "line", text = "x", next = "done" }, done = { kind = "end" } },
}
local translated = Dialogue.new(source, {
  resolveTemplate = function(key, source, args, locale)
    local typedKey: string = key
    local typedSource: string = source
    local typedLocale: string = locale
    local typedArg: string | number | boolean = args["name"]
    return { template = typedSource, locale = typedLocale }
  end,
})
local view = translated:snapshot()
reveal:present(view)
