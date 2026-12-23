---
icon: lucide/link
---

# Ropes and cloth

Use a strand for a swinging lamp, a trailing tail or a lock of hair.
Use a sheet for cloth. These helpers simulate visual motion in 2D and
handle their own 120 Hz substeps.

## Hang a lamp

```tua
local rope = Motion.rope({ length = 104, segments = 4, iterations = 16 })
rope:pin(100, 60)
rope:update(1 / 60)
local lampX, lampY = rope:tip()
```

Call `pin(x, y)` before each update to move the support. The first pin
places the entire strand. Later pins move the root while the free end
swings. Each simulation tick samples the straight path between the
previous and current anchor positions. Use `reset(x, y)` to teleport the
whole strand without a kick.

Draw consecutive pairs from `rope:position(1)` through
`rope:position(rope.segments + 1)`. The first point is the root.
Call `rope:release()` to drop the strand.

## Add a tail or hair

```tua
local tail = Motion.tail({ length = 64, segments = 8, stiffness = 0.7 })
local strand = Motion.hair({ gravity = 480 })
tail:pin(140, 90)
strand:pin(140, 48)
tail:update(1 / 60)
strand:update(1 / 60)
```

A tail starts pointing left. A hair strand hangs down. Higher
`stiffness` pulls the strand back toward its initial shape more strongly.
Pin several strands to different points on a head for a fuller effect.

## Drape a sheet

```tua
local cape = Motion.cloth({
  x = 100,
  y = 40,
  width = 80,
  height = 120,
  columns = 8,
  rows = 12,
})
cape:update(1 / 60)
local x, y = cape:position(1, cape.rows)
```

The two top corners start pinned. Set `x` and `y` in the options to
place the top-left corner at spawn. Move a corner with
`pin(column, row, x, y)`. Let go with `release(column, row)`.

## Build custom constraints

Use `Motion.constraints` when you need your own arrangement of points
and links. Each point remembers its previous position. Links pull
neighboring points back toward a chosen separation. The graph exposes
a fixed `step` so your simulation can control the timing.

### Link a cord

```tua
local cord = Motion.constraints({ gravityY = 500, drag = 2, iterations = 10 })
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

### Make a patch of fabric

Start with four points. Pin the top corners, link the edges, and add a
diagonal to resist shear.

```tua
local patch = Motion.constraints({ gravityY = 300, drag = 1 })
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

[Shape and constraint API](reference.md#strands-and-cloth)
