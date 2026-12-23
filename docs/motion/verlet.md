---
icon: lucide/link
---

# Ropes and cloth

Use `Verlet` for a strand that swings under gravity, a cape, or a cable with
a loose end. Each point remembers its previous position. Links pull
neighboring points back toward a chosen separation.

## Hang a cord

```tua
local cord = Verlet.new({ gravityY = 500, drag = 2, iterations = 10 })
local hook = cord:add(80, 40, true)
local tip = hook
for i = 1, 8 do
  local nextPoint = cord:add(80, 40 + i * 12)
  cord:link(tip, nextPoint)
  tip = nextPoint
end

local clock = FixedStep.new(120)
local function tick(dt: number)
  cord:pin(hook, 92, 40)
  cord:step(dt)
end

clock:update(1 / 60, tick)
local x, y = cord:position(tip)
```

The third argument to `add` pins the first point. Replace `92, 40` with
a moving hand or hook. Move the pin **before** stepping the cord.
Call `cord:release(hook)` to let the whole strand fall.

Use a [fixed time step](../fixed-step.md). The difference between consecutive
positions represents one tick of motion. Changing the tick length changes
how that motion carries forward.

## Make a patch of fabric

Start with four points. Pin the top corners, link the edges, and add a
diagonal to resist shear.

```tua
local patch = Verlet.new({ gravityY = 300, drag = 1 })
local a = patch:add(0, 0, true)
local b = patch:add(20, 0, true)
local c = patch:add(0, 20)
local d = patch:add(20, 20)
patch:link(a, b)
patch:link(a, c)
patch:link(b, d)
patch:link(c, d)
patch:link(a, d)
patch:step(1 / 120)
```

For a larger sheet, store the point IDs in rows. Share points between
adjacent cells. For hair, use several short strands pinned to the head.

## Tune the result

- **Too stretchy?** Increase `iterations`, reduce the fixed time step, or
  use fewer segments. Each iteration visits every link.
- **Swings for too long?** Raise `drag`. It controls how quickly motion decays.
- **Stretches between two anchors?** Check that the pins are close enough
  for the available length. Pins always stay in place.

The solver handles equal-mass points and distance constraints. It has no
collision detection, self-collision or rigid-body response. Use
[native joints](../collision/physics.md#connect-bodies-with-joints) when
a hanging weight must knock something over.

[Verlet API](reference.md#verlet)
