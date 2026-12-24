---
icon: lucide/move
---

# 2. Move one character

Continue from the project you built in [chapter 1](build-the-courtyard.md).

## Create a player controller

Create `src/player.tua`. The capsule handle owns its resolved feet. The game owns
the velocity and grounded flag, as well as the cyan drawing that shows where
the capsule ended up. Use `SceneCharacter` for the body and `ScenePoint` for
the velocity record.

```tua title="src/player.tua"
local marker = Scene3D.billboardArt(function(p)
  p:setColor(0.24, 0.85, 1)
  p:rectangle("fill", -0.28, -1.22, 0.56, 1.22)
  p:circle("fill", 0, -1.42, 0.22)
end)

type Motion = {
  velocity: ScenePoint,
  grounded: boolean,
}

local function create(world: SceneWorld)
  local body: SceneCharacter = world:addCharacter({
    feet = { x = 1.5, y = 0, z = -4 },
    radius = 0.32,
    height = 1.7,
    maxDrop = 0.12,
    maxSlopeAngle = math.rad(45),
    layer = "actors",
  })
  local state: Motion = {
    velocity = { x = 0, y = 0, z = 0 },
    grounded = true,
  }

  local function move(x: number, z: number, jump: boolean, dt: number)
    local length = math.sqrt(x * x + z * z)
    local speed = 4 / math.max(1, length)
    local vx, vy, vz = x * speed, state.velocity.y, z * speed

    local leavingGround = jump and state.grounded
    if leavingGround then
      vy = 5
    end
    local followGround = state.grounded and not leavingGround
    if followGround then
      vy = 0
    else
      vy = vy - 14 * dt
    end

    local motion = body:move({ x = vx * dt, y = vy * dt, z = vz * dt }, followGround)
    -- Look for support at the resolved pose only while descending or staying level.
    state.grounded = vy <= 0 and (motion.support ~= nil or body:support(0.001) ~= nil)
    if state.grounded then
      vy = 0
    else
      for _, contact in ipairs(motion.contacts) do
        if vy > 0 and contact.normal.y < -0.5 then
          vy = 0
        end
      end
    end
    state.velocity = { x = motion.displacement.x / dt, y = vy, z = motion.displacement.z / dt }
  end

  local function draw(frame: SceneFrame)
    frame:billboardAt(body:shape().feet, { facing = "upright" }, marker)
  end

  return { body = body, state = state, move = move, draw = draw }
end

return { create = create }
```

Read input first, cap diagonal input, and choose the horizontal velocity in units
per second. A grounded jump sets an upward speed of 5 units per second.
Gravity changes vertical speed by `14 * dt` while airborne. Multiply the
resulting velocity by `dt` once more to turn it into this tick's displacement.
`body:move` clips and slides the displacement and commits the corrected feet.

Pass `true` for ground following only if the player began grounded and did
not jump. The `maxDrop` of 0.12 lets the body follow nearby support. At the
far edge it loses support and gravity starts the fall on the next tick.
After resolving movement, use `motion.support` or a tiny support probe while
descending or level to decide whether the player landed. Clear upward velocity
on a ceiling impact. Keep the jump request for one update so holding the key
doesn't trigger a fresh jump at every landing.

## Connect input and drawing

Replace `src/main.tua`. Keep the fixed camera for this stage. It looks along +X
from behind the spawn, so +Z is on its right. Bind movement to named
[controls](../../features/input.md) and map them to world axes: **W** walks along +X,
**A** along −Z and **D** along +Z. Forward keyboard events so a quick tap of
Space still jumps. The update caps large frame steps for this example.

```tua title="src/main.tua"
local yard = require("yard").create()
local actor = require("player").create(yard.world)
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(55) })
camera:lookAt({ x = -8, y = 9, z = -2 }, { x = 4, y = 0, z = -2 })
local controls = input({
  controls = {
    left = { "key:a" },
    right = { "key:d" },
    forward = { "key:w" },
    back = { "key:s" },
    jump = { "key:space" },
  },
})

function love.load()
  love.window.setTitle("Scene3D Courtyard")
end

function love.keyreleased(key: string, scancode: string)
  controls:keyreleased(key, scancode)
end

function love.keypressed(key: string, scancode: string, repeated: boolean)
  controls:keypressed(key, scancode, repeated)
  if key == "g" then
    yard.toggleGate()
  elseif key == "escape" then
    love.event.quit()
  end
end

function love.update(dt: number)
  local step = math.min(dt, 1 / 30)
  if step <= 0 then
    return
  end
  controls:update()
  local x = controls:get("forward") - controls:get("back")
  local z = controls:get("right") - controls:get("left")
  actor.move(x, z, controls:pressed("jump"), step)
end

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera:setViewport(0, 0, width, height)
  yard.world:draw(camera, "solid", function(frame)
    actor.draw(frame)
  end)
  love.graphics.print("W/S along X   A/D along Z   Space jump   G gate   Esc quit", 12, 12)
end

function love.quit()
  yard.world:release()
end
```

## Test movement and collision

Run `tua check`, `tua build` and `tua dev`. Hold **A** from spawn to stop at the blue
wall. Use **D** to return to the ramp's centerline, then hold **W** to climb and
cross onto the platform. Keep going just past the edge and release **W** to watch
the player fall back to the yard. Press **Space** on a flat surface to see the
marker rise and land. **S** walks back along −X, **G** toggles the gate, and
**Esc** quits.

[Next chapter](switch-camera-views.md) · [Series overview](index.md)
