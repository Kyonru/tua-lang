---
icon: lucide/camera
---

# 3. Switch camera views without replacing the player

Continue from the project you built in [chapter 2](move-the-player.md).

## Define the two camera views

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
    view.yaw = view.yaw + dx * 0.003
    view.pitch = math.max(-1, math.min(1, view.pitch - dy * 0.003))
  end

  local function direction(forward: number, right: number): (number, number)
    local x, z = math.cos(view.yaw), math.sin(view.yaw)
    return x * forward - z * right, z * forward + x * right
  end

  local function toggle()
    view.thirdPerson = not view.thirdPerson
  end

  local function aim(world: SceneWorld, body: SceneCharacter): boolean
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

## Connect mouse look and movement

Replace `src/main.tua` to wire mouse look, view-relative movement and the view
toggle into the existing controller.

```tua title="src/main.tua"
local yard = require("yard").create()
local actor = require("player").create(yard.world)
local camera = require("view").create()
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

## Try both views

Run `tua check`, `tua build` and `tua dev`. Look with the **mouse**, walk with
**WASD**, and press **Tab** while walking or just after pressing **Space**. The
cyan marker should disappear in first person and return in third person.
Your walk or jump continues from the same position and velocity because the
toggle changes only the camera mode. Near the blue wall, turn to put the wall
behind you. The third-person view moves closer or uses the eye instead of
showing the far side of the wall. **G** still toggles the gate, and **Esc** quits.

[Next chapter](route-the-enemy.md) · [Series overview](index.md)
