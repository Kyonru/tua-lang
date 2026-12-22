local files = {
  assets = {
    "sprites",
    "fonts",
    "sounds",
    "shaders",
    "same.png",
    "same.jpg",
    "close.png",
    "bad-name.png",
  },
  ["assets/sprites"] = { "player.png" },
  ["assets/fonts"] = { "title.ttf" },
  ["assets/sounds"] = { "jump.wav" },
  ["assets/shaders"] = { "effect.glsl" },
}
local created, released = 0, 0
local broken = false
-- File contents for hot-reload fingerprints; `false` marks a removed file.
local contents = {}
local reads = 0
local staleSignal = false
local function resource(path)
  assert(not broken, "invalid " .. path)
  assert(contents[path] ~= false, "missing " .. path)
  created = created + 1
  local value = { path = path, released = false }
  function value:release()
    assert(not self.released)
    self.released = true
    released = released + 1
  end
  function value:clone()
    return resource(path)
  end
  return value
end

love = {
  filesystem = {
    getDirectoryItems = function(path)
      return files[path]
    end,
    getInfo = function(path, filter)
      if files[path] then
        return { type = "directory" }
      end
      if path == ".tuahotreload" then
        return staleSignal and { type = "file" } or nil
      end
      if filter == nil then
        return { type = "file" }
      end
    end,
    read = function(path)
      reads = reads + 1
      local content = contents[path]
      if content == false then
        return nil
      end
      return content or "original"
    end,
  },
  data = {
    hash = function(_, bytes)
      return "hash:" .. bytes
    end,
  },
  graphics = { newImage = resource, newFont = resource, newShader = resource },
  audio = { newSource = resource },
}
local Assets = require("tuaassets")
local Scope = require("tuascope")

for _, reverse in ipairs({ false, true }) do
  local root = Assets.new("assets")
  local first, second = Scope.new(), Scope.new()
  local a, b = root:scope(first, "A"), root:scope(second, "B")
  assert(#root:inspect() == 0)
  local image = a.sprites.player
  assert(image == a.sprites.player and image == b.sprites.player)
  assert(a.fonts.title(20) == b.fonts.title(20))
  assert(a.fonts.title(20) ~= a.fonts.title(24))
  assert(a.sounds.jump ~= b.sounds.jump)
  assert(a.shaders.effect ~= b.shaders.effect)
  assert(a["same.png"] ~= a["same.jpg"])
  assert(a["close.png"] ~= nil and a["bad-name"] ~= nil)
  assert(not pcall(function()
    return a.same
  end))
  assert(not pcall(function()
    return a.sprites.missing
  end))
  local function loader(path, suffix)
    return path .. suffix
  end
  assert(a:load("data.txt", loader, "!") == b:load("data.txt", loader, "!"))
  assert(a:load("data.txt", loader, "?") ~= a:load("data.txt", loader, "!"))

  broken = true
  assert(not root:reload("sprites/player.png"))
  assert(a.sprites.player == image and not image.released)
  broken = false
  assert(root:reload("sprites/player.png"))
  assert(root:revision() == 1 and image.released)
  image = a.sprites.player
  assert(image == b.sprites.player)

  if reverse then
    first, second = second, first
  end
  first:close()
  assert(not image.released)
  second:close()
  assert(image.released and #root:inspect() == 0)
  root:close()
  assert(created == released)
end

local root = Assets.new("assets")
local owner = Scope.new()
local view = root:scope(owner)
local job = view:preload("Level", { "sprites/player.png", { path = "fonts/title.ttf", size = 20 } })
job:update(0, 10)
assert(job.completed == 1 and job.progress == 0.5)
broken = true
job:update()
assert(job.done and job.failed == 1 and #job.errors == 1 and job.slowestPath)
broken = false
job:retry()
job:update()
assert(job.done and job.failed == 0 and job.progress == 1)
local cancelled = view:preload("Cancelled", { "sounds/jump.wav" })
cancelled:cancel()
cancelled:update()
assert(cancelled.cancelled and cancelled.completed == 0)
cancelled:retry()
cancelled:update()
assert(cancelled.done and cancelled.failed == 0)
owner:close()
root:close()
assert(created == released)

-- A limited inspection is the first records of the full sorted list, so the
-- Runtime Inspector's sample stays stable between refreshes.
local inspected = Assets.new("assets")
local inspectedOwner = Scope.new()
local inspectedView = inspected:scope(inspectedOwner, "Inspected")
local _ = inspectedView.sprites.player
_ = inspectedView.sounds.jump
_ = inspectedView.shaders.effect
_ = inspectedView["same.png"]
_ = inspectedView.fonts.title(24)
_ = inspectedView.fonts.title(12)
local everything = inspected:inspect()
assert(#everything == 6)
for index = 2, #everything do
  assert(everything[index - 1].path <= everything[index].path)
end
for _ = 1, 3 do
  local sample = inspected:inspect(3)
  assert(#sample == 3)
  for index = 1, 3 do
    assert(sample[index].id == everything[index].id)
  end
end
inspectedOwner:close()
inspected:close()

-- A signal file left by an earlier dev session does not turn on hot reload:
-- an ordinary run neither reads nor hashes the assets it loads.
staleSignal = true
local plain = Assets.new("assets")
local plainOwner = Scope.new()
local plainView = plain:scope(plainOwner)
local _ = plainView.sprites.player
assert(reads == 0)
plainOwner:close()
plain:close()
staleSignal = false

-- Under `tua dev`, edited files are replaced after a rebuild. A failed
-- replacement keeps the working handle and is retried after the next edit.
package.loaded.tuahotreload = {}
local dev = Assets.new("assets")
local devOwner = Scope.new()
local devView = dev:scope(devOwner)
local live = devView.sprites.player
assert(reads == 1)
assert(Assets._refreshAll() and dev:revision() == 0)
contents["assets/sprites/player.png"] = "edited"
assert(Assets._refreshAll())
assert(dev:revision() == 1 and live.released and devView.sprites.player ~= live)
live = devView.sprites.player
contents["assets/sprites/player.png"] = "broken"
broken = true
local refreshed, refreshMessage = Assets._refreshAll()
assert(not refreshed and refreshMessage:find("invalid", 1, true), refreshMessage)
assert(dev:revision() == 1 and not live.released and devView.sprites.player == live)
broken = false
assert(Assets._refreshAll() and dev:revision() == 2 and live.released)
live = devView.sprites.player
-- A removed file keeps its live handle and directory entry until it returns.
contents["assets/sprites/player.png"] = false
refreshed = Assets._refreshAll()
assert(not refreshed and not live.released and devView.sprites.player == live)
contents["assets/sprites/player.png"] = "restored"
assert(Assets._refreshAll() and dev:revision() == 3 and live.released)
devOwner:close()
dev:close()
package.loaded.tuahotreload = nil
assert(created == released)

local failed = Assets.new("assets", {
  processors = {
    image = function()
      error("processor failed")
    end,
  },
})
assert(not pcall(function()
  return failed.sprites.player
end))
assert(#failed:inspect() == 0 and created == released)
failed:close()
