local __tua_context = require("factory").context
local __tua_events = require("factory").events
local __tua_actions = require("factory").actions
type __TuaDialogueDocument = {
  read schemaVersion: number,
  read entry: string,
  read documentId: string,
  read context: typeof(__tua_context),
  read bindings: { DialogueBinding },
  read events: typeof(__tua_events),
  read actions: typeof(__tua_actions),
  read nodes: { [string]: DialogueNode },
}
local __tuaDocument: __TuaDialogueDocument = {
  schemaVersion = 6,
  context = __tua_context,
  bindings = {
    { name = "nickname", path = "context.nickname" },
    { name = "visits", path = "locals.visits" },
    { name = "coins", path = "context.player.missing" },
  },
  events = __tua_events,
  actions = __tua_actions,
  documentId = "bound",
  entry = "buy",
  nodes = {
    ["buy"] = {
      kind = "action",
      name = "purchase",
      id = "bound.purchase",
      success = "check",
      failure = "done",
      payload = { ["item"] = 2, ["extra"] = true },
      source = { line = 7, column = 1 },
    },
    ["check"] = {
      kind = "branch",
      condition = {
        { op = "path", path = "context.player.coins" },
      },
      yes = "yes",
      no = "done",
    },
    ["yes"] = {
      kind = "line",
      text = "Allowed.",
      textId = "bound.yes",
      events = {
        { kind = "notice", id = "bound.notice", source = { line = 13, column = 1 }, anchor = "shown", delay = 0, name = "notice", payload = { ["value"] = "wrong" } },
        { kind = "missing", id = "bound.reveal", source = { line = 14, column = 1 }, anchor = "revealed", delay = 0, name = "notice", payload = { ["value"] = 2 } },
      },
      next = "@line:bound.after",
    },
    ["@line:bound.after"] = {
      kind = "line",
      text = "Finished.",
      textId = "bound.after",
      next = "@end",
    },
    ["done"] = {
      kind = "line",
      text = "Done.",
      textId = "bound.done",
      next = "@end",
    },
    ["@end"] = { kind = "end" },
  },
}
return __tuaDocument
