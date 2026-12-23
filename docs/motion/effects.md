---
icon: lucide/audio-waveform
---

# Named effects

Pick an effect by name, then decide who updates it. Use a standalone
offset when gameplay owns the coordinates. Pass a presentation object
to let a group apply the offset for you.

## Float a collectible

Create one effect for the coin. Add its offset when you draw, so the
collision box can stay at the coin's original position.

```tua
local coin = { x = 120, y = 80 }
local float = Motion.bob({
  amplitude = 6,
  frequency = 1,
})

function love.update(dt: number)
  float:update(dt)
end

function love.draw()
  local y = coin.y + float.value
  love.graphics.circle("fill", coin.x, y, 8)
end
```

The coin moves six pixels above and below its starting point once per
second. Change `frequency` to 2 for two cycles per second. Give each coin
a different `phase` in radians to stagger their motion.

## Shake a camera

Keep camera tracking and shake in separate tables. Apply the shake
offset to the view transform after tracking the player.

```tua
local offset = { x = 0, y = 0 }

local function onImpact()
  Motion.shake(offset, {
    strength = 8,
    duration = 0.3,
  })
end

onImpact()
Motion.update(1 / 60)
local drawX, drawY = offset.x, offset.y
```

In a game, call `Motion.update(dt)` once in `love.update`. Shake ends
automatically and removes its offset. Several effects can share an object.
Each applies only its own change. Overwriting an animated field with an
absolute position every frame would erase the previous offset and cause
drift. Keep that base position separate.

## Pause effects with a scene

Use a group when effects should follow the same clock or share a cleanup
point. A group can manage both standalone offsets and presentation objects.

```tua
local level = Motion.group()
local barrel = { x = 80 }
local kick = Motion.recoil(barrel, {
  group = level,
  strength = 10,
})
local glow = Motion.oscillate({
  group = level,
  frequency = 2,
})

level:update(1 / 60)
level:pause()
level:resume()
kick:reset()
level:clear()
assert(glow:isFinished())
assert(barrel.x == 80)
```

Call `level:update(dt)` only while that group should advance.
A [screen visit](../screens.md) can register `level:clear()` with
`visit:defer` to remove active offsets and release targets on exit.

| How it was created | What to update |
| --- | --- |
| `Motion.bob()` | `effect:update(dt)` |
| `Motion.bob(coin)` | `Motion.update(dt)` |
| `Motion.bob({ group = level })` | `level:update(dt)` |
| `Motion.bob(coin, { group = level })` | `level:update(dt)` |

Updating a managed effect directly raises an error. Read its `value`, or
`x` and `y` for paired effects. Call `effect:stop()` to remove one effect,
`level:clear()` to clear a group, or `Motion.clear()` for the default group.

## Follow a target or coast

```tua
local follow = Motion.damp(0, 8)
follow.target = 100
local x = follow:update(1 / 60)

local slide = Motion.decay(240, 4)
local displacement = slide:update(1 / 60)
```

Damping closes a fraction of the remaining distance over time. Decay
starts with a velocity and returns total displacement since the start.
For a starting position of 80, draw at `80 + displacement`. Both take a
rate per second. Larger values settle sooner.

Use [springs](springs.md) when a target changes and momentum should carry
through. Choose [Tween](../tweening.md) for custom property values,
durations, easing curves or chained animations.

[All presets and defaults](reference.md#named-effects)
