-- Headless timing in the same LuaJIT runtime used by stock LÖVE games.
function love.conf(t)
  t.identity = "tua-collision-benchmark"
  t.window = false
  t.modules.window = false
  t.modules.graphics = false
  t.modules.audio = false
  t.modules.sound = false
end
