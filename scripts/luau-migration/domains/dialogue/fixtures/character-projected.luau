local __tua_characters_1 = require("factory")
type __TuaDialogueDocument = {
  read schemaVersion: number,
  read entry: string,
  read nodes: { [string]: DialogueNode },
}
local __tuaDocument: __TuaDialogueDocument = {
  schemaVersion = 10,
  entry = "start",
  nodes = {
    start = {
      kind = "line",
      text = "Welcome",
      speaker = __tua_characters_1.Guide.name,
      portrait = __tua_characters_1.Guide.portrait,
      expression = "happy",
      expressions = __tua_characters_1.Guide.expressions,
      speech = assert(__tua_characters_1.Guide.speech, "required profile"),
      next = "@end",
    },
    ["@end"] = { kind = "end" },
  },
}
return __tuaDocument
