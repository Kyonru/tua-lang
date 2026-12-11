-- Test the configuration constructor using the actual bundled anim8/player
-- runtimes. A deterministic graphics stub makes the same trace possible on
-- Lua 5.1 and stock LÖVE's LuaJIT without a graphics context.
local root = assert(arg[1])
package.path = root .. "/vendor/runtime/?.lua;" .. package.path

local quads = {}
local draws = {}
love = {
  graphics = {
    newImage = function(path)
      return {
        path = path,
        getWidth = function()
          return 128
        end,
        getHeight = function()
          return 128
        end,
      }
    end,
    newQuad = function(x, y, w, h, iw, ih)
      local quad = { x, y, w, h, iw, ih }
      quads[#quads + 1] = quad
      function quad:getViewport()
        return x, y, w, h
      end
      return quad
    end,
    draw = function(image, quad, ...)
      draws[#draws + 1] = { image.path, quad, ... }
    end,
    push = function() end,
    pop = function() end,
    translate = function() end,
    rotate = function() end,
    scale = function() end,
    shear = function() end,
  },
}

local new = require("tuaspritesheet")
local head = new({
  image = "hat.png",
  frame = { width = 16, height = 16 },
  animations = { idle = { column = 0, fps = 1 } },
}, { "idle" }, {})
local loops = {}
local body = new({
  image = "hero.png",
  frame = { width = 16, height = 16, left = 2, top = 3, border = 1 },
  origin = { x = 8, y = 16 },
  animations = {
    zebra = {
      frames = { { from = 0, to = 1, row = 0 }, { column = 0, row = 1 } },
      durations = { 0.1, 0.2, 0.3 },
      markers = { { frame = 1, name = "step" }, { frame = 1, name = "sound" } },
      metadata = {
        {},
        { origin = { x = 10, y = 15 }, trimX = 2, trimY = 3, sourceWidth = 20, sourceHeight = 22 },
        {},
      },
      onLoop = function(animation, count)
        loops[#loops + 1] = count
        animation:pause()
      end,
    },
    alpha = {
      column = 1,
      row = 0,
      frame = { width = 8, height = 8 },
      fps = 4,
      onLoop = "pauseAtStart",
    },
  },
  children = {
    hat = { sheet = head, x = 4, y = -8 },
    cap = { sheet = head, scaleX = 2 },
  },
}, { "zebra", "alpha" }, { "hat", "cap" })

assert(body.animationOrder[1] == "zebra" and body.animationOrder[2] == "alpha")
assert(body.childOrder[1] == "hat" and body.childOrder[2] == "cap")
assert(body.children.cap.scaleX == 2 and body.children.cap.scaleY == 1)
local frames = body.animations.zebra.frames
assert(#frames == 3 and frames[1][1] == 2 and frames[1][2] == 3)
assert(frames[2][1] == 19 and frames[3][2] == 20)
assert(body.animations.alpha.frames[1][3] == 8)
assert(body.frameMetadata.zebra[2].originX == 10 and body.frameMetadata.zebra[2].trimY == 3)
assert(body.frameMetadata.zebra[1].sourceWidth == 16)
assert(not body.looping.alpha and body.looping.zebra)

local first, second = body:player(), body:player("alpha")
assert(first.name == "zebra" and second.name == "alpha")
assert(first.animations.zebra.frames == body.animations.zebra.frames)
assert(first.animations.zebra.intervals == body.animations.zebra.intervals)
assert(first.animations.zebra.durations == body.animations.zebra.durations)
assert(first.animations.zebra ~= body.animations.zebra)
assert(first:child("hat").name == "idle" and first:child("cap") ~= first:child("hat"))
local events = {}
for _, name in ipairs({ "step", "sound" }) do
  first:on(name, function(who, marker, animation, frame)
    assert(who == first and animation == "zebra" and frame == 2)
    events[#events + 1] = marker
  end)
end
first:update(0.15)
assert(table.concat(events, ",") == "step,sound")
assert(second.animation.position == 1 and first.animation.position == 2)
first:draw(10, 20)
assert(#draws == 3 and draws[1][1] == "hero.png" and draws[2][1] == "hat.png")
assert(draws[1][8] == 8 and draws[1][9] == 12)
first:update(0.5)
assert(#loops == 1 and not first.playing)
second:update(1)
assert(not second.playing and second.animation.position == 1)

-- Existing custom-player contract and no eager construction of more quads.
local quadCount = #quads
body:player()
assert(#quads == quadCount)
print("sprite constructor runtime checks passed")
