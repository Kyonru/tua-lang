local game = require("game")
local waypoints = {
  { x = 0, z = -4.3 },
  { x = 1.1, z = -2.7 },
  { x = 3.95, z = -1.4 },
  { x = 5.3, z = -3.7 },
  { x = 0, z = -2.4 },
  { x = 0, z = 2.7 },
  { x = 2.1, z = 2.1 },
  { x = -1.2, z = 2.65 },
  { x = 0, z = 4 },
  { x = 0, z = 8.8 },
  { x = 0.4, z = 9.5 },
  { x = 0, z = 11 },
}
local waypoint = 1
local cameraRetracted = false
local deliveredFrame
local restarted = false
local sceneMeshes = 0

local function capture(name)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name .. ".png"
  love.graphics.captureScreenshot(function(data)
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local function setup(context)
  assert(game.snapshot().phase == "ready")
  local newMesh = love.graphics.newMesh
  love.graphics.newMesh = function(...)
    sceneMeshes = sceneMeshes + 1
    return newMesh(...)
  end
  context.key("return", true)
end

-- The replay never turns, so the camera keeps looking toward +Z and D steers toward -X.
local function steer(context, x, z)
  context.key("d", x < -0.075)
  context.key("a", x > 0.075)
  context.key("w", z > 0.075)
  context.key("s", z < -0.075)
end

local function beforeFrame(context)
  if restarted then
    return
  end
  local state = game.snapshot()
  if state.cameraClipped and not cameraRetracted then
    capture("camera-retracted")
  end
  cameraRetracted = cameraRetracted or state.cameraClipped
  if state.phase == "won" then
    steer(context, 0, 0)
    if not deliveredFrame then
      assert(state.ball.radius >= 1 and #state.ball.cargo >= 6)
      assert(state.ball.exhausted == 0, "a production movement tick exhausted its contact budget")
      assert(cameraRetracted, "the route should pass behind a wall that clips the camera")
      assert(love.window.getVSync() == 1)
      love.keypressed("v")
      assert(love.window.getVSync() == 0)
      capture("salvage-delivered")
      print(
        string.format(
          "Delivered %d pieces, radius %.3f, %.1f seconds left",
          #state.ball.cargo,
          state.ball.radius,
          state.remaining
        )
      )
      deliveredFrame = context.frame
    elseif context.frame == deliveredFrame + 2 then
      love.keypressed("v")
      assert(love.window.getVSync() == 1)
      love.keypressed("r")
      restarted = true
    end
    return
  end
  assert(state.phase == "running")
  local target = assert(waypoints[waypoint], "entered the dock without qualifying")
  local ball = state.ball
  local x = target.x - ball.center.x
  local z = target.z - ball.center.z
  if x ^ 2 + z ^ 2 < 0.20 then
    waypoint = waypoint + 1
    return
  end
  if context.frame % 120 == 0 then
    print(
      string.format(
        "Waypoint %d at (%.2f, %.2f, %.2f), cargo %d",
        waypoint,
        ball.center.x,
        ball.center.y,
        ball.center.z,
        #ball.cargo
      )
    )
  end
  steer(context, x - ball.velocity.x * 0.17, z - ball.velocity.z * 0.17)
  context.key("space", waypoint == 1)
end

local function verify()
  assert(restarted, "the game should finish and draw after reset")
  local reset = game.snapshot()
  assert(reset.phase == "ready" and #reset.ball.cargo == 0 and reset.remaining == 120)
  assert(sceneMeshes == 1, "pickup and reset must reuse the initial scene mesh")
  print(
    "SALVAGE_NATIVE_OK steering, boost, acquisition, ramp, dock, camera, restart, one scene mesh"
  )
end

return { setup = setup, beforeFrame = beforeFrame, verify = verify }
