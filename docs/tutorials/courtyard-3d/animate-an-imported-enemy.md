---
icon: lucide/person-standing
---

# 6. Animate an imported enemy

Continue from [chapter 5](import-static-models.md). Replace the painted enemy
with Kenney's figurine from the same Prototype Kit. The enemy keeps the capsule,
graph and gate-replanning logic you already wrote. The animation follows the
movement that collision resolution actually allowed.

## 1. Import the animated figurine

Extract `Models/GLB format/figurine.glb` from the same Kenney ZIP into
`models/figurine.glb`. From the courtyard project root, you can use `unzip`
with the path to your downloaded ZIP.

```sh
unzip -p /path/to/kenney_prototype-kit.zip 'Models/GLB format/figurine.glb' > models/figurine.glb
```

The figurine reuses the shared `models/Textures/colormap.png` from Chapter 5.
Keep both GLBs in `models/`.

Append this second pipeline to `tua.toml`. `animation = true` tells Tua to
preserve the hierarchy and named animation clips. This asset animates rigid
body parts through their node transforms. The same playback API also handles
supported skinned GLBs.

```toml title="tua.toml"
[[asset_pipelines]]
name = "figurine"
builtin = "scene3d-model"
inputs = ["models/figurine.glb", "models/Textures/colormap.png"]
output = "src/generated/figurine"
options = { source = "models/figurine.glb", animation = true }
```

## 2. Create a player for the imported clips

Create `src/figurine.tua`. Load the shared model once and give the enemy one
`model:instance()` with its own playback clock. `clipNames()` returns the
imported names, including `idle` and `walk`. The next line in the example
prints that list at startup. Use the names as written in the source GLB.

```tua title="src/figurine.tua"
type Point = { x: number, y: number, z: number }

local function create()
  local model = require("generated.figurine.model").load()
  local actor = model:instance()
  local clips = model:clipNames()
  print("Figurine clips: " .. table.concat(clips, ", "))
  local clip = "idle"
  local yaw = 0
  actor:play(clip)

  local function update(dt: number, dx: number, dz: number)
    local moving = dx * dx + dz * dz > (0.05 * dt) ^ 2
    if moving then
      yaw = math.atan2(dx, dz)
    end
    local nextClip = moving and "walk" or "idle"
    if nextClip ~= clip then
      actor:transitionTo(nextClip, 0.15)
      clip = nextClip
    end
    actor:update(dt)
  end

  local function draw(frame, feet: Point)
    actor:draw(frame, {
      position = feet,
      yaw = yaw,
      scale = { x = 1.5, y = 1.5, z = 1.5 },
    })
  end

  local function release()
    model:release()
  end

  return { update = update, draw = draw, release = release }
end

return { create = create }
```

The resolved horizontal displacement determines whether the enemy is moving
and which direction it faces. If it stops at a goal or waits for a route, blend
back to `idle`. Call `transitionTo` when the desired clip changes so it keeps
advancing on later ticks. The 0.15-second blend softens the pose change.
`actor:update(dt)` advances the clock once per simulation tick, and each draw
uses the same pose. The `scale` makes the figurine easy to see in the courtyard.

## 3. Drive the visual from the resolved feet

In `src/main.tua`, add this line just after
`local props = require("props").create(yard.world)`.

```tua
local enemyVisual = require("figurine").create()
```

Inside `love.update`, replace the line `runner.move(step)` with this block.
Measure movement after calling the existing follower so animation follows
actual displacement, even when the capsule stops early.

```tua
local before = runner.body:shape().feet
runner.move(step)
local after = runner.body:shape().feet
enemyVisual.update(step, after.x - before.x, after.z - before.z)
```

Inside the `world:draw` callback, replace `runner.draw(frame)` with
`enemyVisual.draw(frame, runner.body:shape().feet)`. The figurine's pivot is at
its feet, so pass the capsule's feet directly as its world-space position.
At the start of `love.quit`, add `enemyVisual.release()` before releasing the
crate.

## 4. Watch it walk, detour and idle

Run `tua check`, `tua build`, and `tua dev`. From spawn, press **Tab** for
first person and turn around with the **mouse**. The figurine starts behind
you. Face its start position, then use **R** to restart its route. Use **WASD**
to move for a better view of the gate.

| Try it | What to look for |
| --- | --- |
| Leave the gate open and press **R** | The figurine walks through the gate and idles at its goal. |
| Press **G** to close the gate, then press **R** | The figurine turns at the waypoints, walks the detour, and idles at the same goal. |
| Keep the gate closed, press **B**, then press **R** | The HUD reads **No route** and the figurine idles at spawn. Press **B** again to reopen the detour and resume the walk. |

**Space** still jumps and **Esc** quits. The clip changes the visible pose.
The capsule and route continue to determine where the enemy can go. See the
[model and playback reference](../../features/experimental-3d/reference.md#models-and-playback)
for clip durations, one-shots, and playback controls. The
[complete courtyard example](https://github.com/Kyonru/tua-lang/tree/main/examples/3d/courtyard-3d) contains the finished source and assets.

[Previous chapter](import-static-models.md) · [Series overview](index.md)
