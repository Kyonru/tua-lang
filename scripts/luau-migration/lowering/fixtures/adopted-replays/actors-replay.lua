-- Observe the original example's actual callbacks; do not replace its update
-- or renderer. Upvalue access is replay-only, not a game API requirement.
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

local updateGame = love.update
local quitGame = love.quit
local walker = binding(updateGame, "walker")
local attacker = binding(updateGame, "attacker")
local expectedContacts = 0
local pausedTime

local function setup()
  assert(walker ~= attacker)
  assert(walker.asset == attacker.asset)
  assert(walker.clip.name == "walk" and attacker.clip.name == "attack")
  assert(walker:playbackState() == "playing" and attacker:playbackState() == "playing")
end

local function beforeFrame(context)
  if context.frame == 2 then
    love.keypressed("p")
    pausedTime = attacker.time
  elseif context.frame == 5 then
    assert(attacker.time == pausedTime and attacker:playbackState() == "paused")
    love.keypressed("space")
    assert(attacker:playbackState() == "playing")
  elseif context.frame == 30 then
    assert(expectedContacts == 1)
    love.keypressed("w")
    assert(attacker.clip.name == "walk")
  end
end

local function afterFrame()
  expectedContacts = expectedContacts + attacker:markerCrossings("attack", 0.5)
  assert(binding(updateGame, "attackContacts") == expectedContacts)
end

local function verify()
  assert(expectedContacts == 1 and binding(updateGame, "attackContacts") == 1)
  assert(walker.clip.name == "walk" and attacker.clip.name == "walk")
  assert(walker:playbackState() == "playing" and attacker:playbackState() == "playing")
  assert(walker.time ~= attacker.time)
  quitGame()
end

return { setup = setup, beforeFrame = beforeFrame, afterFrame = afterFrame, verify = verify }
