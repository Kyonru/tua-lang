---
icon: lucide/signpost
---

# 4. Give an enemy a route

Continue from the project you built in [chapter 3](switch-camera-views.md).

## Define waypoints and the enemy controller

Create `src/enemy.tua`. Start with a directed graph of feet positions. Waypoint 1
is the enemy's current feet, 4 is the goal, and 2 and 3 take it around the gate
at x = -3. Waypoint 5 lets it retreat to the spawn side to find the detour when the
gate closes during an approach.

```tua title="src/enemy.tua"
local marker = Scene3D.billboardArt(function(p)
  p:setColor(1, 0.34, 0.31)
  p:rectangle("fill", -0.25, -0.95, 0.5, 0.95)
  p:circle("fill", 0, -1.16, 0.2)
end)

type Point = { x: number, y: number, z: number }

type RouteState = {
  points: { Point },
  route: { number }?,
  nextStep: number,
  status: string,
}

local function create(world: SceneWorld)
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
  local blockers: SceneQueryFilter = { mask = { ground = true, cover = true }, ignore = body }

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

  local function draw(frame: SceneFrame)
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

## Connect replanning to the game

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
local controls = input({
  controls = {
    left = { "key:a" },
    right = { "key:d" },
    forward = { "key:w" },
    back = { "key:s" },
    jump = { "key:space" },
  },
})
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

function love.keyreleased(key: string, scancode: string)
  controls:keyreleased(key, scancode)
end

function love.keypressed(key: string, scancode: string, repeated: boolean)
  controls:keypressed(key, scancode, repeated)
  if key == "tab" then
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
  controls:update()
  local forward = controls:get("forward") - controls:get("back")
  local right = controls:get("right") - controls:get("left")
  local x, z = camera.direction(forward, right)
  actor.move(x, z, controls:pressed("jump"), step)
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

## Test the detour

Run `tua check`, `tua build` and `tua dev`. Move with **WASD** and the **mouse**,
jump with **Space**, switch views with **Tab**, and quit with **Esc**. From
spawn, press **Tab** for first person and turn around with the mouse. The red
enemy starts behind you. Face its start position and press **R** to watch it
set off. After each gate or barricade change, press **R** to repeat the run.

| Try it | What to look for |
| --- | --- |
| Leave the gate open and press **R** | The red enemy goes through the gate, and the HUD shows **Direct route complete**. |
| Press **G** to close the gate, then press **R** | The enemy walks around the gate's far end and reaches the same goal. The HUD shows **Detour complete**. |
| Keep the gate closed, press **B** to lower the barricade, then press **R** | The HUD shows **No route** and the enemy stays at spawn. Press **B** again and it takes the detour. |

Tua supplies retained geometry, collision resolution, spatial queries and
search over a graph. This game chooses where to place the colliders, how fast
actors move, when gravity applies, where the camera aims, which links are
walkable and when to request a new route.

You now have a playable courtyard using procedural art. The next two chapters
add a textured crate and replace the painted enemy with a Kenney figurine.

[Next chapter](import-static-models.md) · [Series overview](index.md)
