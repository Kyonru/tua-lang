local runtime = arg[1] or "vendor/runtime"
package.path = runtime .. "/?.lua;" .. package.path
local Dialogue = require("tuadialogue")
local source = {
  entry = "hello",
  nodes = {
    hello = { kind = "line", text = "Hello", next = "question" },
    question = {
      kind = "choice",
      options = {
        { id = "again", text = "Again", target = "hello" },
        { id = "leave", text = "Leave", target = "done" },
      },
    },
    done = { kind = "end" },
  },
}
local first, second = Dialogue.new(source), Dialogue.new(source)
assert(first:snapshot().state == "idle" and not first:advance())
first:start()
source.nodes.hello.text = "external mutation"
local view = first:snapshot()
assert(view.node.text == "Hello" and #view.node.options == 0)
view.node.text = "renderer mutation"
assert(first:snapshot().node.text == "Hello")
assert(not first:choose("leave"))
assert(first:advance())
assert(first:snapshot().node.text == "")
assert(not first:advance() and not first:choose("missing"))
view = first:snapshot()
view.node.options[1].target = "done"
assert(first:choose("again") and first:snapshot().nodeId == "hello")
assert(second:snapshot().state == "idle")
assert(first:advance() and first:choose("leave"))
assert(first:snapshot().state == "completed" and not first:advance())
first:start()
local generation = first:snapshot().generation
assert(first:cancel() and not first:cancel())
assert(first:snapshot().generation > generation)
assert(not pcall(function() first:start(false) end))
first:start("question")
assert(first:snapshot().state == "awaiting_choice")
first:dispose()
first:dispose()
assert(first:snapshot().state == "disposed" and not first:advance())
assert(not pcall(function() first:start() end))
for _, invalid in ipairs({
  { entry = "absent", nodes = {} },
  { entry = "a", nodes = { a = { kind = "line", text = "x", next = "absent" } } },
  { entry = "a", nodes = { a = { kind = "choice", options = {} } } },
  { entry = "a", nodes = { a = { kind = "unknown" } } },
}) do
  assert(not pcall(Dialogue.new, invalid))
end
print("Dialogue: isolated sessions, owned snapshots, explicit progression and lifecycle passed")

-- Typography is resolved once per presentation; nested styles take precedence.
local typography = {
  schemaVersion = 12,
  font = "document.ttf",
  styleFonts = { thought = "thought.ttf", radio = "radio.ttf" },
  entry = "line",
  nodes = {
    line = { kind = "line", font = "speaker.ttf", text = "Hello à!", richText = "Hello [style=thought][style=radio]à[/style]![/style]", next = "reply" },
    reply = { kind = "choice", options = {
      { id = "yes", text = "Yes", richText = "[style=thought]Yes[/style]", target = "done", font = "choice.ttf" },
    } },
    done = { kind = "end" },
  },
}
local fonts = Dialogue.new(typography, { font = "fallback.ttf", styleFonts = { radio = "override.ttf" } })
fonts:start()
local fontNode = fonts:snapshot().node
assert(fontNode.font == "speaker.ttf")
assert(fontNode.presentation.runs[1].font == "speaker.ttf")
assert(fontNode.presentation.runs[2].font == "override.ttf")
assert(fontNode.presentation.runs[2].startByte == 7 and fontNode.presentation.runs[2].endByte == 8)
assert(fontNode.presentation.runs[3].font == "thought.ttf")
fontNode.presentation.runs[2].font = "mutated"
assert(fonts:snapshot().node.presentation.runs[2].font == "override.ttf")
fonts:advance()
assert(fonts:snapshot().node.font == "document.ttf")
assert(fonts:snapshot().node.options[1].font == "choice.ttf")
assert(fonts:snapshot().node.options[1].presentation.runs[1].font == "thought.ttf")
local defaultFont = Dialogue.new({ entry = "line", nodes = {
  line = { kind = "line", text = "Hi", next = "done" }, done = { kind = "end" },
} }, { font = "fallback.ttf" })
defaultFont:start()
assert(defaultFont:snapshot().node.font == "fallback.ttf")
assert(not pcall(Dialogue.new, typography, { font = false }))
