---
icon: lucide/waves
---

# Springs

Use a spring when a target can change mid-motion and the current velocity
should carry through. The spring keeps a position, a target and a velocity.
Create it once and pass elapsed **seconds** to `update`.

## Kick a value and let it settle

```tua
local recoil = Motion.spring(0, { frequency = 5, damping = 0.65 })

local function fire()
  recoil:impulse(120)
end

fire()
local offset = recoil:update(1 / 60)
assert(offset > 0)
```

Use the returned offset when drawing the weapon. Another shot adds velocity.
Setting `recoil.target = 4` moves the resting point. Calling `recoil:reset(0)`
snaps both position and target to zero and clears the velocity.

## Follow a moving point

```tua
local follow = Motion.spring2(0, 0, { frequency = 3, damping = 1 })

local function followPlayer(x: number, y: number, dt: number)
  follow:setTarget(x, y)
  return follow:update(dt)
end

local cameraX, cameraY = followPlayer(320, 180, 1 / 60)
```

For a [Vec2](../vectors.md) player position, pass `player.x, player.y`.
Vector springs return two or three numbers so you can use the components
directly without creating a new vector each frame.

## Tune the feel

| Change | Effect |
| --- | --- |
| Raise `frequency` | Faster response. Try 3 Hz for camera tracking or 8 Hz for a short kick. |
| `damping = 0` | Sustained oscillation with no energy loss. |
| `damping = 0.5` | A visible overshoot before settling. |
| `damping = 1` | Critical damping. A step from rest approaches the target without overshoot. |
| `damping = 2` | A slower approach from rest. |

The solver integrates a constant target analytically over each update.
If the target changes every frame, the path depends on when you sample it.
Use [FixedStep](../fixed-step.md) when simulation timing matters.

For simple smoothing, use [`math.damp`](../vectors.md). For a prescribed
duration, use [Tween](../tweening.md). If the motion should pull on a rigid
body, use a [physical spring](../collision/physics.md#make-a-physical-spring).

[Spring API and sleep behavior](reference.md#spring)
