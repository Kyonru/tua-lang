-- From the checkout root:
-- TUA_BUMP_REFERENCE=/path/to/bump.lua love benchmarks/collision-love
local function nativeBenchmark()
  local Physics = require("tuaphysics")
  local count, samples, ticks = 400, 5, 30
  local dt = 1 / 120

  local function setup(wrapped)
    local integration = wrapped
      and Physics.new({
        layers = { "ball", "ground" },
        gravityY = 420,
        sleep = false,
      })
    local world = integration and integration.native or love.physics.newWorld(0, 420, false)
    local ground = love.physics.newBody(world, count * 16, 200, "static")
    local floor =
      love.physics.newFixture(ground, love.physics.newRectangleShape(count * 32 + 64, 12))
    if integration then
      integration:register(floor, { layer = "ground", owner = 0 })
    end
    local balls, out = {}, {}
    for i = 1, count do
      local body = love.physics.newBody(world, i * 32, 60, "dynamic")
      local fixture = love.physics.newFixture(body, love.physics.newCircleShape(6))
      if integration then
        integration:register(fixture, { layer = "ball", owner = i })
      end
      balls[i] = body
    end
    local function step()
      if integration then
        integration:step(dt, out)
      else
        world:update(dt)
      end
    end
    for _ = 1, 240 do
      step()
    end
    local function checksum()
      local sum = 0
      for _, body in ipairs(balls) do
        sum = sum + body:getY()
      end
      return sum
    end
    return {
      step = step,
      checksum = checksum,
      close = function()
        if integration then
          integration:close()
        else
          world:destroy()
        end
      end,
    }
  end
  local native, typed = setup(false), setup(true)
  local function sample(instance)
    collectgarbage("collect")
    local start = os.clock()
    for _ = 1, ticks do
      instance.step()
    end
    return (os.clock() - start) * 1000 / ticks
  end
  local rawTimes, typedTimes = {}, {}
  for i = 1, samples do
    if i % 2 == 1 then
      rawTimes[i], typedTimes[i] = sample(native), sample(typed)
    else
      typedTimes[i], rawTimes[i] = sample(typed), sample(native)
    end
    assert(math.abs(native.checksum() - typed.checksum()) < 0.001)
  end
  table.sort(rawTimes)
  table.sort(typedTimes)
  print(
    string.format(
      "Native steady-state: %d dynamic bodies, raw %.3f ms / tick, typed %.3f ms / tick",
      count,
      rawTimes[3],
      typedTimes[3]
    )
  )
  native.close()
  typed.close()
end

function love.load()
  local ok, problem = pcall(function()
    local stress = os.getenv("TUA_COLLISION_STRESS")
    if stress then
      assert(loadfile("benchmarks/collision-platforms.lua"))(stress)
      return
    end
    dofile("benchmarks/collision.lua")
    nativeBenchmark()
  end)
  if not ok then
    print(problem)
  end
  love.event.quit(ok and 0 or 1)
end
