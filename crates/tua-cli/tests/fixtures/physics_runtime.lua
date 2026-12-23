local Physics = require("tuaphysics")

local function run()
  local frames, preSolved, deferred, callbackCount = 0, false, false, 0
  local physics, removable
  physics = Physics.new({
    layers = { "ball", "ground", "trigger", "ignored" },
    gravityY = 240,
    onContact = function(event)
      assert(not physics.native:isLocked())
      assert(event.a.owner and event.b.owner)
      callbackCount = callbackCount + 1
    end,
    preSolve = function(a, b, contact)
      assert(physics.native:isLocked())
      assert(a.fixture and b.fixture and contact)
      if not preSolved then
        preSolved = true
        assert(not pcall(physics.remove, physics, a))
        physics:defer(function()
          assert(not physics.native:isLocked())
          assert(removable and physics:destroyBody(removable))
          deferred = true
        end)
      end
    end,
  })
  local function box(kind, x, y, width, height, layer, owner, options)
    local body = love.physics.newBody(physics.native, x, y, kind)
    local shape = love.physics.newRectangleShape(width, height)
    local fixture = love.physics.newFixture(body, shape, 1)
    options = options or {}
    options.layer, options.owner = layer, owner
    return body, physics:register(fixture, options)
  end

  local ball, player = box("dynamic", 0, 0, 12, 12, "ball", "player", {
    collidesWith = { "ground", "trigger", "ball" },
  })
  local ground, groundOwner = box("static", 0, 180, 400, 20, "ground", "ground")
  local triggerBody, trigger =
    box("static", 0, 60, 120, 12, "trigger", "trigger", { sensor = true })
  local ignoredBody, ignored = box("static", 0, 100, 120, 12, "ignored", "ignored")
  removable = love.physics.newBody(physics.native, 400, 0, "static")
  physics:register(love.physics.newFixture(removable, love.physics.newCircleShape(5)), {
    layer = "ground",
    owner = "deferred",
  })
  assert(physics:inspect().fixtures == 5)
  local otherWorld = love.physics.newWorld()
  local otherBody = love.physics.newBody(otherWorld)
  local otherFixture = love.physics.newFixture(otherBody, love.physics.newCircleShape(5))
  assert(not pcall(physics.register, physics, otherFixture, { layer = "ball", owner = "foreign" }))
  otherWorld:destroy()

  local out = {}
  local entered, exited, landed = false, false, false
  for _ = 1, 480 do
    frames = frames + 1
    assert(physics:step(1 / 120, out) == out)
    for _, event in ipairs(out) do
      local hitTrigger = event.a == trigger or event.b == trigger
      local hitGround = event.a == groundOwner or event.b == groundOwner
      assert(event.a ~= ignored and event.b ~= ignored)
      if hitTrigger then
        assert(event.sensor)
        if event.kind == "enter" then
          entered = true
        elseif event.kind == "exit" then
          exited = true
        end
      elseif hitGround and event.kind == "enter" then
        landed = true
      end
    end
  end
  assert(entered and exited and landed and preSolved and deferred and callbackCount >= 3)
  assert(removable:isDestroyed())
  assert(
    ball:getY() > 150 and ball:getY() < 180,
    "ball must pass sensor/ignored fixture and land on ground"
  )
  assert(physics:contains(player) and physics:contains(trigger))

  -- Native joints and bodies are owned by the integrated world.
  local anchor = love.physics.newBody(physics.native, 80, 20, "static")
  local bob = love.physics.newBody(physics.native, 80, 60, "dynamic")
  local bobHandle = physics:register(love.physics.newFixture(bob, love.physics.newCircleShape(6)), {
    layer = "ball",
    owner = 7,
  })
  local joint = love.physics.newDistanceJoint(anchor, bob, 80, 20, 80, 60, false)
  assert(physics:inspect().joints == 1)
  physics:step(1 / 60, out)
  assert(physics:destroyBody(bob) and not physics:contains(bobHandle))
  assert(joint:isDestroyed() and physics:inspect().joints == 0)

  -- Manual native removal is detected on the next step or inspect.
  ignoredBody:destroy()
  physics:step(1 / 60, out)
  assert(not physics:contains(ignored) and physics:inspect().fixtures == 3)
  assert(physics:remove(trigger) and not physics:remove(trigger))
  assert(trigger.fixture:isDestroyed() and not triggerBody:isDestroyed())
  assert(physics:destroyBody(ball) and not physics:contains(player))
  assert(physics:inspect().fixtures == 1)
  assert(not ground:isDestroyed())
  physics:close()
  physics:close()
  assert(ground:isDestroyed() and anchor:isDestroyed())
  assert(not pcall(physics.step, physics, 1 / 60))
  print("PHYSICS_RUNTIME_OK", frames)
end

function love.load()
  local ok, problem = pcall(run)
  if not ok then
    print(problem)
  end
  love.event.quit(ok and 0 or 1)
end
