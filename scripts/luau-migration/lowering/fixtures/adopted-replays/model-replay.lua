-- Both visible model poses correspond to the original collision-only boxes.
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

local placements = binding(love.draw, "placements")
local crate = binding(love.draw, "crate")
local world = binding(love.draw, "world")
local quitGame = love.quit

local function near(left, right)
  return math.abs(left - right) < 0.00001
end

local function verify()
  assert(#placements == 2 and placements[1] ~= placements[2])
  assert(near(placements[1].yaw, math.pi / 2) and placements[2].yaw == 0)
  local bounds = crate:bounds()
  for index, x in ipairs({ -0.8, 0.8 }) do
    local pose = placements[index]
    assert(near((bounds.max.x - bounds.min.x) * pose.scale.x, 1))
    assert(near((bounds.max.y - bounds.min.y) * pose.scale.y, 1))
    assert(near((bounds.max.z - bounds.min.z) * pose.scale.z, 1))
    local hit = world:raycast({
      origin = { x = x, y = 3, z = 0 },
      direction = { x = 0, y = -1, z = 0 },
    }, 5)
    assert(hit and near(hit.point.y, 1) and hit.normal.y == 1)
  end
  quitGame()
end

return { verify = verify }
