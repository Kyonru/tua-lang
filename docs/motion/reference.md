---
icon: lucide/book-open
---

# Motion API reference

All three modules are independent and work with Lua 5.1, LuaJIT and LÖVE.
Use the module name directly in Tua. In plain Lua, require `tuaspring`,
`tuaik` or `tuaverlet`. No module installs callbacks or runs its own clock.

## Spring

- `Spring.new(value, options?)` returns a `ScalarSpring`.
- `Spring.vec2(x, y, options?)` returns a `VectorSpring2`.
- `Spring.vec3(x, y, z, options?)` returns a `VectorSpring3`.

All axes start at their target with zero velocity. Vector methods accept
and return separate numeric components. The table below uses the 2D form.
For 3D add a third component to each coordinate list.

| Scalar | Vector | Behavior |
| --- | --- | --- |
| `s.target = value` | `s:setTarget(x, y)` | Change the resting position. Keep velocity. |
| `s:impulse(speed)` | `s:impulse(vx, vy)` | Add velocity in units per second. |
| `s:update(dt)` | `s:update(dt)` | Advance by nonnegative seconds. Return the new value or components. |
| `s:reset(value)` | `s:reset(x, y)` | Set position and target. Clear velocity. |
| `s:isSleeping()` | `s:isSleeping()` | True when all axes are at rest at their targets. |

Read `position` and `velocity` on a scalar or a vector axis such as
`s.x.position` or `s.y.velocity`. You can also assign an individual axis target.

| `SpringOptions` | Default | Range and units |
| --- | --- | --- |
| `frequency` | 5 | Positive natural frequency in Hz |
| `damping` | 1 | Nonnegative damping ratio |
| `threshold` | 0.0001 | Nonnegative tolerance for both absolute position error and absolute velocity |

Each axis snaps to rest when both measurements are at or below the
threshold after a positive step. Zero disables approximate snapping.
Changing a target or applying an impulse wakes the affected axis.
Each spring caches the coefficients for its last update interval.

## IK

Both 2D solvers expose `solve(x, y, targetX, targetY) -> number` and
`tip() -> (number, number)`. The return value of `solve` is the
remaining Euclidean distance in world units. Read coordinates after solving.

| Constructor | Joint access | Cost |
| --- | --- | --- |
| `IK.twoBone(options) -> TwoBoneIK` | `joint()` returns the middle x, y | Closed-form solution |
| `IK.chain(options) -> IKChain` | `joint(i)` returns x, y for indices 1 through bone count + 1 | At most two passes over the bones per iteration, plus setup |

| `TwoBoneOptions` | Default | Meaning |
| --- | --- | --- |
| `upper`, `lower` | Required | Positive lengths |
| `bend` | 1 | 1 or −1 selects the side of the root-to-tip line |
| `minAngle`, `maxAngle` | 0, π | Minimum and maximum flexion in radians, ordered within [0, π] |

With no angle limits the arm can reach distances from the absolute
difference of the lengths to their sum. A target at the root reuses
the last direction, initially positive X. A fully folded equal-length
arm puts its elbow perpendicular to that direction.

| `IKChainOptions` | Default | Meaning |
| --- | --- | --- |
| `lengths` | Required | Nonempty array of positive lengths, copied on creation |
| `iterations` | 8 | Positive integer pass-pair limit |
| `tolerance` | 0.5 | Nonnegative remaining distance for early exit |

Unreachable targets use the nearest possible reach. A fully extended
chain can bend again when the target moves inward. Chains have no
per-joint angle limits. Reuse the solver to retain its previous pose.

## Verlet

`Verlet.new(options?) -> VerletGraph` stores points and links for one
simulation. Point IDs are local to the graph. Keep the graph as long
as the effect is active and drop it when finished.

| `VerletOptions` | Default | Meaning |
| --- | --- | --- |
| `gravityX`, `gravityY` | 0, 0 | Acceleration in units per second squared |
| `drag` | 0 | Nonnegative decay rate per second |
| `iterations` | 6 | Positive integer number of constraint passes per tick |

| Method | Behavior |
| --- | --- |
| `add(x, y, pinned?) -> number` | Add a point at rest. Free by default. Return its one-based ID. |
| `link(a, b, length?)` | Join distinct IDs at a positive rest length. Defaults to their current distance. |
| `position(id) -> (number, number)` | Read a point's x and y. |
| `pin(id, x, y)` | Move the point, clear its motion and hold it in place. |
| `release(id)` | Allow the point to move again. |
| `step(dt)` | Advance by a positive, fixed number of seconds. Apply drag, gravity and link corrections. |

Each step visits the points once and each link once per iteration.
Two free points split a correction equally. A single free point takes
the entire correction. A link between two pins leaves both untouched.
