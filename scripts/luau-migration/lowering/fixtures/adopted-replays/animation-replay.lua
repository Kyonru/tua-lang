-- Read the real player instances owned by the example callbacks.
local function binding(callback, wanted)
  for index = 1, math.huge do
    local name, value = debug.getupvalue(callback, index)
    if not name then
      break
    end
    if name == wanted then
      return value
    end
  end
  error("missing authored callback binding: " .. wanted)
end

local lid = binding(love.update, "lid")
local arm = binding(love.update, "arm")
local model = binding(love.quit, "model")
local quitGame = love.quit

local function verify(context)
  assert(lid ~= arm and lid.asset == model and arm.asset == model)
  assert(model:clipDuration("open") == 1 and model:clipDuration("reach") == 1)
  assert(lid.clip.name == "open" and arm.clip.name == "reach")
  assert(lid:playbackState() == "playing" and arm:playbackState() == "playing")
  assert(math.abs(lid.time - context.time) < 0.00001)
  assert(math.abs(arm.time - context.time) < 0.00001)
  assert(lid.nodes ~= arm.nodes and lid.geometry ~= arm.geometry)
  quitGame()
end

return { verify = verify }
