local mode = assert(os.getenv("TUA_BENCHMARK_FIXTURE"))
local images, filters, sounds = 0, 0, 0
if mode == "large" then
  -- This contributor fixture's two asset files are deliberately placeholders.
  -- Exercise emitted loader calls and values, not real graphics decoding.
  love = {
    graphics = {
      newImage = function(path)
        assert(path == "assets/player.png")
        images = images + 1
        return {
          setFilter = function(_, min, mag)
            assert(min == "nearest" and mag == "nearest")
            filters = filters + 1
          end,
        }
      end,
    },
    audio = {
      newSource = function(path, kind)
        assert(path == "assets/jump.wav" and kind == "static")
        sounds = sounds + 1
        return { path = path, kind = kind }
      end,
    },
  }
end
local result = require("main")
assert(result.player.name == "Ada")
if mode == "small" then
  assert(result.player.hp == 99)
elseif mode == "medium" then
  assert(result.player.stats.hp == 97)
  assert(result.player.pos.x == 1 and result.player.pos.y == 0)
  assert(result.enemy.kind == "slime" and result.enemy.hp == 20)
  assert(result.enemy.pos.x == 12 and result.enemy.pos.y == 4)
  assert(require("legacy").clamp(-5) == 0)
  assert(require("legacy").clamp(5) == 5)
else
  assert(result.player.stats.hp == 99 and result.player.stats.alive)
  assert(result.player.pos.x == 10 and result.player.pos.y == 0)
  assert(result.title == "HP: 100")
  assert(images == 2 and filters == 3)
  local sound = require("assets").loadJumpSound()
  assert(sound.kind == "static" and sounds == 1)
end
print(mode .. " fixture runtime behavior passed")
