local Controller = require("controller")
local function noop() end
local chatter = 0
local function backend()
  return {
    stop = noop,
    pause = noop,
    resume = noop,
    dispose = noop,
    volume = noop,
    voice = function()
      return false
    end,
    speaking = function()
      return false
    end,
    chatter = function()
      chatter = chatter + 1
      return true
    end,
    wordStart = function()
      return true
    end,
  }
end
local Staging = require("staging_layout")
local mara = Staging.resolve("cast.mara.name", "staging.mara.left")
local ivo = Staging.resolve("cast.ivo.name", "staging.ivo.right")
local center = Staging.resolve("cast.mara.name", "staging.mara.center")
assert(mara.portrait == "left" and ivo.portrait == "right")
assert(ivo.y == 0.7, "scene override")
assert(center.anchor == "screen" and center.y == 0 and center.portrait == "left")
assert(Staging.resolve("cast.beacon.name").portrait == "none")
center.x = 0
assert(Staging.resolve("cast.mara.name", "staging.mara.center").x == 0.5)
for _, size in ipairs({ { 640, 480 }, { 1120, 720 } }) do
  local left = Staging.geometry(mara, size[1], size[2], false)
  local right = Staging.geometry(ivo, size[1], size[2], false)
  local middle = Staging.geometry(
    Staging.resolve("cast.mara.name", "staging.mara.center"),
    size[1],
    size[2],
    false
  )
  assert(left.bounds.x < right.bounds.x and middle.bounds.y < left.bounds.y)
  assert(left.bounds.y + left.bounds.height < left.left.y)
  assert(right.bounds.x + right.bounds.width <= size[1] - 32)
  assert(middle.tailX == nil and left.tailX ~= nil)
  assert(left.tailX == left.left:center() and right.tailX == right.right:center())
  assert(left.captions.y == left.left.y + left.left.height + 8)
end
local stage = Staging.new()
local cached = stage("cast.ivo.name", "intro", 800, 600, false)
assert(stage("cast.ivo.name", "intro", 800, 600, false) == cached)
assert(stage("cast.ivo.name", "intro", 799, 600, false).right.width == 80)
assert(stage("cast.ivo.name", "intro", 800, 600, true).right.width == 112)
local host = Controller.new(backend(), backend(), "staging")
host.settings.reducedMotion = true
host.update(0)
assert(host.player():snapshot().node.speakerKey == "cast.mara.name")
assert(host.modal(), "staging reserves priority over announcements")
assert(host.save())
host.locale()
assert(host.player():snapshot().node.speakerKey == "cast.mara.name")
assert(host.player():snapshot().node.presentation.resolvedLocale == "fr")
host.settings.entry = "rich"
host.reset()
assert(host.player():snapshot().node.textId == "rich.palette")
host.restore()
assert(host.settings.entry == "staging" and host.settings.locale == "fr")
assert(host.player():snapshot().node.presentation.resolvedLocale == "fr")
for _, option in ipairs({ 1, 2 }) do
  host.reset()
  local steps = 0
  while host.player():snapshot().state ~= "completed" do
    steps = steps + 1
    assert(steps < 30, "staging must terminate")
    if host.player():snapshot().state == "awaiting_choice" then
      host.settings.selected = option
    end
    host.advance()
  end
  assert(not host.save(), "terminal checkpoint is unavailable")
end
host.settings.entry = "start"
host.reset()
assert(host.player():snapshot().state == "awaiting_advance")
host.dispose()
print("SHOWCASE_STAGING_OK precedence, bounds, locale, document restore, both branches")
