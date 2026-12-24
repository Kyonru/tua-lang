---
icon: lucide/bone
---

# Inverse kinematics

Inverse kinematics (IK) finds a pose from a target. Give the solver the
base and target in the same 2D coordinate space. It keeps the bone lengths
and tells you where the joints ended up.

## Reach with an arm

```tua
local arm = IK.twoBone({ upper = 48, lower = 42, bend = -1 })
local miss = arm:solve(100, 150, 166, 140)
local elbowX, elbowY = arm:joint()
local handX, handY = arm:tip()
assert(miss == 0)
```

Draw the upper segment from `(100, 150)` to the elbow, then draw the lower
segment from the elbow to the hand. A hand can reach at most 90 units from
this shoulder. At a target distance of 105, the solver returns 15 and the
hand stays 90 units away.

- Use `bend = -1` to bend upward for a target directly to the right in
  LÖVE screen coordinates. Use `1` for the other side.
- Restrict the elbow with `minAngle` and `maxAngle`. Angles measure flexion
  in radians, from straight at zero to fully folded at `math.pi`.
- For foot placement, move the character first. Use a
  [segment query](../collision/kinematic.md#query-the-world) to find the
  ground, then solve from hip to foot. Keep the character collider in charge
  of gameplay movement.

## Reach with a chain

Use a chain for several linked segments. The base stays anchored while
the tip tries to reach the target.

```tua
local hose = IK.chain({
  lengths = { 30, 28, 26, 24 },
  iterations = 12,
  tolerance = 0.25,
})

local miss = hose:solve(40, 90, 110, 60)
local baseX, baseY = hose:joint(1)
local tipX, tipY = hose:tip()
assert(baseX == 40 and baseY == 90)
```

Four lengths produce five joints. Draw consecutive pairs from `joint(1)`
through `joint(5)`. Keep the chain between updates so it can start from
the last pose.

The solver uses **FABRIK**. One pass pulls the tip to the target and works
back toward the base. The next restores the base and works out to the tip.
It stops at the tolerance or the iteration budget. Check the returned
distance when the last few units matter, especially near full extension.

A chain follows its target without inertia. For a dangling end, use
[a rope](verlet.md). For smoothing, pass a [spring's](springs.md) output
to `solve`.

[IK options and edge cases](reference.md#ik)
