---
icon: lucide/footprints
---

# Move a player and route an enemy in 3D

Build a courtyard from procedural geometry, then walk up its ramp, jump from
its platform and switch between first and third person. An enemy crosses the
yard through an open gate and takes the long way when you close it.

Install the [Tua CLI](../installation.md) and LÖVE 11. Use a Tua build with
experimental Scene3D support. From an empty directory, run `mkdir src` and
create this file beside it.

```toml title="tua.toml"
source = "src"
out = "build"
target = "love11-luajit"

[scene3d]
enabled = true
```

After each stage, run these commands from the directory containing `tua.toml`.
Quit the game before starting the next stage.

```sh
tua check
tua build
tua dev
```

The [complete courtyard example](https://github.com/Kyonru/tua-lang/tree/main/examples/tutorials/courtyard-3d)
contains the final stage. The [Scene3D API reference](../experimental-3d/reference.md)
and [options and results](../experimental-3d/records.md) cover signatures and fields.

## 1. Build a walkable courtyard

Create `src/yard.tua`. The heightfield samples 13 × 9 vertices at construction.
The interior is flat at Y = 0, and the outer samples rise slightly. X and Z are
horizontal and Y is up. Think of one world unit as roughly one meter in this game.
A character's feet sit at the bottom of its upright capsule. A box or ramp uses
the center of its bounds, so subtract or add half its size to find a face.

The ramp rises along +X from X = 3 to X = 7. At the high end its surface is at
Y = 1.4. The platform starts at X = 7 with its top at Y = 1.4 and the same Z
span. These shared edges let the player cross the seam on foot.

```tua title="src/yard.tua"
local function create()
  local world = Scene3D.world()
  local field = Scene3D.heightfield({
    originX = -10,
    originZ = -8,
    cellsX = 12,
    cellsZ = 8,
    spacingX = 2,
    spacingZ = 2,
  }, function(x: number, z: number): number
    if x == -10 or x == 14 or math.abs(z) == 8 then
      return 0.3
    end
    return 0
  end)
  world:addTerrain(field, { color = { 0.32, 0.55, 0.37 } }, { layer = "ground" })
  world:addRamp({
    center = { x = 5, y = 0.7, z = -4 },
    size = { x = 4, y = 1.4, z = 2.6 },
    layer = "ground",
    color = { 0.65, 0.52, 0.33 },
  })
  world:addBox({
    center = { x = 8, y = 0.7, z = -4 },
    size = { x = 2, y = 1.4, z = 2.6 },
    layer = "ground",
    color = { 0.92, 0.74, 0.41 },
  })
  world:addBox({
    center = { x = 1.7, y = 1.1, z = -6 },
    size = { x = 3.6, y = 2.2, z = 0.4 },
    layer = "cover",
    color = { 0.26, 0.49, 0.77 },
  })
  world:addBox({
    center = { x = 2.5, y = 1.1, z = 0 },
    size = { x = 3, y = 2.2, z = 0.4 },
    layer = "cover",
    color = { 0.26, 0.49, 0.77 },
  })
  local gate = world:addBox({
    center = { x = 0, y = 3.5, z = 0 },
    size = { x = 2, y = 2.2, z = 0.4 },
    layer = "cover",
    color = { 0.96, 0.54, 0.16 },
  })
  local gateOpen = true
  local function toggleGate(): boolean
    gateOpen = not gateOpen
    gate:setTransform({ center = { x = 0, y = gateOpen and 3.5 or 1.1, z = 0 } })
    return gateOpen
  end
  return { world = world, toggleGate = toggleGate }
end

return { create = create }
```

Terrain, ramp, platform, walls and gate all participate in world collisions.
Their `ground` and `cover` layers give queries a way to select them. Raising the
gate moves its collider with the visible box. A decorative box can opt out with
`collision = false`. The painted actors in later stages are draw submissions.
Only their registered capsules participate in queries.

Create `src/main.tua` with a fixed camera.

```tua title="src/main.tua"
local yard = require("yard").create()
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(55) })
camera:lookAt({ x = 11, y = 12, z = -16 }, { x = 1, y = 0, z = -1 })

function love.load()
  love.window.setTitle("Scene3D Courtyard")
end

function love.keypressed(key: string)
  if key == "g" then
    yard.toggleGate()
  elseif key == "escape" then
    love.event.quit()
  end
end

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera:setViewport(0, 0, width, height)
  yard.world:draw(camera, "solid")
  love.graphics.print("G gate   Esc quit", 12, 12)
end

function love.quit()
  yard.world:release()
end
```

Run `tua check`, `tua build` and `tua dev`. Press **G** to lower or raise the orange
gate and **Esc** to quit. The ramp should meet the top of the tan platform, and the
lowered gate should land beside the blue divider.

## 2. Move one character

Create `src/player.tua`. The capsule handle owns its resolved feet. The game owns
the velocity and grounded flag, as well as the cyan drawing that shows where
the capsule ended up.

```tua title="src/player.tua"
local marker = Scene3D.billboardArt(function(p)
  p:setColor(0.24, 0.85, 1)
  p:rectangle("fill", -0.28, -1.22, 0.56, 1.22)
  p:circle("fill", 0, -1.42, 0.22)
end)

type Motion = {
  velocity: { x: number, y: number, z: number },
  grounded: boolean,
}

local function create(world)
  local body = world:addCharacter({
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

  local function draw(frame)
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

Replace `src/main.tua`. Keep the fixed camera for this stage and map the keys
directly onto world axes. The update caps large frame steps for this example.

```tua title="src/main.tua"
local yard = require("yard").create()
local actor = require("player").create(yard.world)
local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(55) })
camera:lookAt({ x = 11, y = 12, z = -16 }, { x = 1, y = 0, z = -1 })
local jump = false

function love.load()
  love.window.setTitle("Scene3D Courtyard")
end

function love.keypressed(key: string)
  if key == "space" then
    jump = true
  elseif key == "g" then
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
  local x = (love.keyboard.isDown("w") and 1 or 0) - (love.keyboard.isDown("s") and 1 or 0)
  local z = (love.keyboard.isDown("a") and 1 or 0) - (love.keyboard.isDown("d") and 1 or 0)
  actor.move(x, z, jump, step)
  jump = false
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

Run `tua check`, `tua build` and `tua dev`. Hold **D** from spawn to stop at the blue
wall. Use **A** to return to the ramp's centerline, then hold **W** to climb and
cross onto the platform. Keep going just past the edge and release **W** to watch
the player fall back to the yard. Press **Space** on a flat surface to see the
marker rise and land. **S** walks back along −X, **G** toggles the gate, and
**Esc** quits.

## 3. Switch camera views without replacing the player

Create `src/view.tua`. Mouse deltas change yaw and pitch in both views. Movement
uses horizontal forward and right vectors derived from yaw, so looking up
leaves the movement direction on the ground.

```tua title="src/view.tua"
type View = {
  yaw: number,
  pitch: number,
  thirdPerson: boolean,
}

local function create()
  local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(65) })
  local view: View = {
    yaw = 0,
    pitch = 0,
    thirdPerson = true,
  }

  local function turn(dx: number, dy: number)
    view.yaw = view.yaw - dx * 0.003
    view.pitch = math.max(-1, math.min(1, view.pitch - dy * 0.003))
  end

  local function direction(forward: number, right: number): (number, number)
    local x, z = math.cos(view.yaw), math.sin(view.yaw)
    return x * forward + z * right, z * forward - x * right
  end

  local function toggle()
    view.thirdPerson = not view.thirdPerson
  end

  local function aim(world, body): boolean
    local feet = body:shape().feet
    local x, z = direction(1, 0)
    if view.thirdPerson then
      local target = { x = feet.x, y = feet.y + 1.05, z = feet.z }
      local tilt = math.max(-0.25, math.min(1.05, 0.32 - view.pitch))
      local distance = 3.6
      local delta = {
        x = -x * math.cos(tilt) * distance,
        y = math.sin(tilt) * distance,
        z = -z * math.cos(tilt) * distance,
      }
      local hit = world:sweepSphere(target, 0.22, delta, { ignore = body })
      local fraction = hit and math.max(0, hit.fraction - 0.02) or 1
      if fraction * distance >= 0.6 then
        camera:lookAt({
          x = target.x + delta.x * fraction,
          y = target.y + delta.y * fraction,
          z = target.z + delta.z * fraction,
        }, target)
        return true
      end
    end

    -- A tight corner can leave no usable orbit. Draw from the eye for this frame.
    local eye = { x = feet.x, y = feet.y + 1.56, z = feet.z }
    camera:lookAt(eye, {
      x = eye.x + x * math.cos(view.pitch),
      y = eye.y + math.sin(view.pitch),
      z = eye.z + z * math.cos(view.pitch),
    })
    return false
  end

  return { camera = camera, turn = turn, direction = direction, toggle = toggle, aim = aim }
end

return { create = create }
```

Each draw reads the same resolved feet. First person places the eye 1.56 units
above the feet and aims along yaw and pitch. Third person looks at a target 1.05
units above the feet from an orbit of up to 3.6 units. Sweep a small sphere from
that target toward the desired eye. `ignore = body` skips the player's own
capsule, which contains the target. On a wall hit, use a fraction just short of
the contact. A very short orbit uses the first-person eye for that frame.
Draw the cyan marker only when the follow camera has a usable orbit.

Replace `src/main.tua` to wire mouse look, view-relative movement and the view
toggle into the existing controller.

```tua title="src/main.tua"
local yard = require("yard").create()
local actor = require("player").create(yard.world)
local camera = require("view").create()
local jump = false

function love.load()
  love.window.setTitle("Scene3D Courtyard")
  love.mouse.setRelativeMode(true)
end

function love.keypressed(key: string)
  if key == "space" then
    jump = true
  elseif key == "tab" then
    camera.toggle()
  elseif key == "g" then
    yard.toggleGate()
  elseif key == "escape" then
    love.event.quit()
  end
end

function love.mousemoved(x: number, y: number, dx: number, dy: number)
  camera.turn(dx, dy)
end

function love.update(dt: number)
  local step = math.min(dt, 1 / 30)
  if step <= 0 then
    return
  end
  local forward = (love.keyboard.isDown("w") and 1 or 0) - (love.keyboard.isDown("s") and 1 or 0)
  local right = (love.keyboard.isDown("d") and 1 or 0) - (love.keyboard.isDown("a") and 1 or 0)
  local x, z = camera.direction(forward, right)
  actor.move(x, z, jump, step)
  jump = false
end

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera.camera:setViewport(0, 0, width, height)
  local showPlayer = camera.aim(yard.world, actor.body)
  yard.world:draw(camera.camera, "solid", function(frame)
    if showPlayer then
      actor.draw(frame)
    end
  end)
  love.graphics.print("WASD move   Space jump   Mouse look   Tab view   G gate   Esc quit", 12, 12)
end

function love.quit()
  yard.world:release()
end
```

Run `tua check`, `tua build` and `tua dev`. Look with the **mouse**, walk with
**WASD**, and press **Tab** while walking or just after pressing **Space**. The
cyan marker should disappear in first person and return in third person.
Your walk or jump continues from the same position and velocity because the
toggle changes only the camera mode. Near the blue wall, turn to put the wall
behind you. The third-person view moves closer or uses the eye instead of
showing the far side of the wall. **G** still toggles the gate, and **Esc** quits.

## 4. Give an enemy a route

Create `src/enemy.tua`. Start with a directed graph of feet positions. Waypoint 1
is the enemy's current feet, 4 is the goal, and 2 and 3 take it around the left
side. Waypoint 5 lets it retreat to the spawn side to find the detour when the
gate closes during an approach.

```tua title="src/enemy.tua"
local marker = Scene3D.billboardArt(function(p)
  p:setColor(1, 0.34, 0.31)
  p:rectangle("fill", -0.25, -0.95, 0.5, 0.95)
  p:circle("fill", 0, -1.16, 0.2)
end)

type Point = { x: number, y: number, z: number }

type RouteState = {
  points: Point[],
  route: number[]?,
  nextStep: number,
  status: string,
}

local function create(world)
  local body = world:addCharacter({
    feet = { x = 0, y = 0, z = -4 },
    radius = 0.28,
    height = 1.4,
    maxDrop = 0.1,
    layer = "actors",
  })
  local state: RouteState = {
    points = {},
    nextStep = 2,
    status = "",
  }
  local blockers = { mask = { ground = true, cover = true }, ignore = body }

  local function plan()
    local shape = body:shape()
    state.points = {
      shape.feet,
      { x = -3, y = 0, z = -4 },
      { x = -3, y = 0, z = 4 },
      { x = 0, y = 0, z = 4 },
      { x = 0, y = 0, z = -4 },
    }
    local links = { { 4, 2, 5 }, { 3 }, { 4 }, {}, { 2, 4 } }
    local route = world:routeCapsule(shape, state.points, links, 1, 4, blockers)
    state.route = route
    state.nextStep = 2
    if route then
      state.status = #route == 2 and "Direct route" or "Detour"
    else
      state.status = "No route"
    end
  end

  local function move(dt: number)
    local route = state.route
    if not route or state.nextStep > #route then
      return
    end
    local goal = state.points[route[state.nextStep]]
    local feet = body:shape().feet
    local x, z = goal.x - feet.x, goal.z - feet.z
    local distance = math.sqrt(x * x + z * z)
    if distance > 0.001 then
      local fraction = math.min(1, 2.2 * dt / distance)
      local motion = body:move({ x = x * fraction, y = 0, z = z * fraction }, true, blockers)
      local dx, dz = goal.x - motion.feet.x, goal.z - motion.feet.z
      if dx * dx + dz * dz > 0.000001 then
        return
      end
    end
    state.nextStep = state.nextStep + 1
    if state.nextStep > #route then
      state.status = state.status .. " complete"
    end
  end

  local function draw(frame)
    frame:billboardAt(body:shape().feet, { facing = "upright" }, marker)
  end

  return { body = body, state = state, plan = plan, move = move, draw = draw }
end

return { create = create }
```

`routeCapsule` uses the enemy's radius and height and sweeps along the links
you supplied. The filter selects ground and cover and excludes the enemy
handle. The shortest clear route includes both endpoint IDs, so start following
at array index 2. A clear sweep establishes clearance along the link. Also
verify that each link has walkable ground underneath. This graph stays on the
yard's flat interior, so the follower can move horizontally with ground
following and advance when the resolved feet reach the waypoint. For a graph
with gaps or stairs, author and check suitable links and movement rules.

Replace `src/main.tua`. Replan at spawn and immediately after moving either
blocker. The next route starts from the current resolved feet. If the goal is
disconnected, `routeCapsule` returns `nil` and the follower waits until a blocker
changes or you restart it. A game with other moving obstructions can also
replan when progress stalls.

```tua title="src/main.tua"
local yard = require("yard").create()
local player = require("player")
local view = require("view")
local enemy = require("enemy")
local actor = player.create(yard.world)
local camera = view.create()
local runner = enemy.create(yard.world)
local jump = false
local detourBlocked = false

local barricade = yard.world:addBox({
  center = { x = -3, y = 3.5, z = 0 },
  size = { x = 1.5, y = 2.2, z = 0.4 },
  layer = "cover",
  color = { 0.8, 0.35, 0.25 },
})
runner.plan()

function love.load()
  love.window.setTitle("Scene3D Courtyard")
  love.mouse.setRelativeMode(true)
end

function love.keypressed(key: string)
  if key == "space" then
    jump = true
  elseif key == "tab" then
    camera.toggle()
  elseif key == "g" then
    yard.toggleGate()
    runner.plan()
  elseif key == "b" then
    detourBlocked = not detourBlocked
    barricade:setTransform({ center = { x = -3, y = detourBlocked and 1.1 or 3.5, z = 0 } })
    runner.plan()
  elseif key == "r" then
    yard.world:remove(runner.body)
    runner = enemy.create(yard.world)
    runner.plan()
  elseif key == "escape" then
    love.event.quit()
  end
end

function love.mousemoved(x: number, y: number, dx: number, dy: number)
  camera.turn(dx, dy)
end

function love.update(dt: number)
  local step = math.min(dt, 1 / 30)
  if step <= 0 then
    return
  end
  local forward = (love.keyboard.isDown("w") and 1 or 0) - (love.keyboard.isDown("s") and 1 or 0)
  local right = (love.keyboard.isDown("d") and 1 or 0) - (love.keyboard.isDown("a") and 1 or 0)
  local x, z = camera.direction(forward, right)
  actor.move(x, z, jump, step)
  jump = false
  runner.move(step)
end

function love.draw()
  local width, height = love.graphics.getDimensions()
  camera.camera:setViewport(0, 0, width, height)
  local showPlayer = camera.aim(yard.world, actor.body)
  yard.world:draw(camera.camera, "solid", function(frame)
    if showPlayer then
      actor.draw(frame)
    end
    runner.draw(frame)
  end)
  love.graphics.print("WASD move   Space jump   Mouse look   Tab view   Esc quit", 12, 12)
  love.graphics.print("G gate   B barricade   R restart enemy   " .. runner.state.status, 12, 34)
end

function love.quit()
  yard.world:release()
end
```

Run `tua check`, `tua build` and `tua dev`. Move with **WASD** and the **mouse**,
jump with **Space**, switch views with **Tab**, and quit with **Esc**. For a clear
view of the red enemy, turn left from spawn and look down the gate lane. After
each change, press **R** to restart the enemy from the same feet position.

| Try it | What to look for |
| --- | --- |
| Leave the gate open and press **R** | The red enemy goes through the gate, and the HUD shows **Direct route complete**. |
| Press **G** to close the gate, then press **R** | The enemy goes left around the gate and returns to the same goal. The HUD shows **Detour complete**. |
| Keep the gate closed, press **B** to lower the barricade, then press **R** | The HUD shows **No route** and the enemy stays at spawn. Press **B** again and it takes the detour. |

Tua supplies retained geometry, collision resolution, spatial queries and
search over a graph. This game chooses where to place the colliders, how fast
actors move, when gravity applies, where the camera aims, which links are
walkable and when to request a new route.
