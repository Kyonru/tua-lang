---
icon: lucide/book-open
---

# Motion API reference

Use `Motion` and `IK` directly in Tua. In plain Lua, use
`require("tuamotion")` and `require("tuaik")`. Both work with Lua 5.1,
LuaJIT and LÖVE. Nothing installs callbacks. Pass elapsed time in seconds.

The build selects the effect, spring, shape and constraint runtimes from
literal member reads. For example, `Motion.bob()` needs only the Motion
module and its effects runtime. Dynamic indexing or passing the whole module
to another function keeps all families available. `IK` and `Tween` remain
independent.

## Named effects

Pass options alone for a standalone offset, or a target with the listed
numeric fields followed by optional options to animate it in place.
For example, `Motion.bob({ frequency = 2 })` creates a standalone effect.
`Motion.bob(coin, { frequency = 2 })` animates `coin.y`.
For paired effects, supply both target fields. For example, `Motion.shake`
accepts `{ x = 0, y = 0 }` as a target. Supplying only `y` is an error.

### Continuous effects

| Constructor | Target fields | Amplitude | Frequency | Offset |
| --- | --- | --- | --- | --- |
| `Motion.oscillate` | `value` | 1 | 1 Hz | Sine wave |
| `Motion.bob` | `y` | 6 | 1 Hz | Vertical sine wave |
| `Motion.sway` | `rotation` | 0.1 | 0.5 Hz | Angular sine wave in radians |
| `Motion.orbit` | `x`, `y` | 24 | 0.5 Hz | Circle starting on the positive X axis |
| `Motion.bounce` | `y` | 12 | 1 Hz | Repeated upward arcs in screen coordinates |

`WaveOptions` accepts `amplitude`, positive `frequency` in cycles per second,
`phase` in radians (default zero), and an optional `group`.

### One-shot effects

| Constructor | Target fields | Strength | Duration | Offset |
| --- | --- | --- | --- | --- |
| `Motion.shake` | `x`, `y` | 6 | 0.3 s | Two fading waves at different frequencies |
| `Motion.punch` | `scale` | 0.2 | 0.25 s | Fading scale oscillation |
| `Motion.recoil` | `x` | 8 | 0.18 s | Immediate negative kick that returns to zero |
| `Motion.squash` | `scaleX`, `scaleY` | 0.2 | 0.2 s | Opposing horizontal and vertical scale changes |

`ImpactOptions` accepts `strength`, positive `duration` in seconds and
an optional `group`. `ShakeOptions` also accepts a positive `frequency`
(default 24 Hz). Shake uses a deterministic waveform. It leaves the game's
random sequence untouched.

### Damping and decay

- `Motion.damp(initial, rate?)` returns a `DampedMotion`. Assign
  `effect.target` to change the destination. Reset restores the initial
  value and target.
- `Motion.decay(velocity, rate?)` returns a `MotionEffect` that starts at
  zero and approaches a displacement of `velocity / rate`.

Both use a positive exponential rate per second (default 8). Update them
directly. They run until stopped.

### Play, pause and clean up

Standalone effects expose `update(dt)`. A scalar `MotionEffect` exposes
`value`. A paired `MotionEffect2` exposes
`x` and `y` in the order of the two target fields, including scale offsets
for squash. Offsets apply immediately at creation, including recoil.
Passing a target or a group returns a `ManagedMotionEffect` or
`ManagedMotionEffect2`. Read the same offsets and advance the group.
When you annotate a reusable options table, use `WaveOptions` for a
standalone effect and `WaveOptions<MotionGroup>` for a grouped one.
`ImpactOptions` and `ShakeOptions` follow the same convention.

| Handle method | Behavior |
| --- | --- |
| `update(dt)` | Advance a standalone effect. Return its value or both components. |
| `pause()`, `resume()` | Hold the current offset or continue from it. |
| `reset()` | Start again from time zero and rejoin the original group if managed. |
| `stop()` | Remove the current offset and detach from the group. |
| `isFinished()` | True after stop or completion of a one-shot effect. |

`Motion.group()` returns a `MotionGroup` with `update(dt)`, `pause()`,
`resume()` and `clear()`. Use `Motion.update(dt)` and `Motion.clear()` for
the default group. Clearing stops all active effects in that group.
A bound target uses the default group unless you pass a group in the
options. An unbound offset joins a group only when explicitly assigned one.

Groups manage named continuous and one-shot effects. Advance springs,
damping, decay and shapes directly. See [named effects](effects.md) for
standalone and managed examples.

## Spring

- `Motion.spring(value, options?)` returns a `ScalarSpring`.
- `Motion.spring2(x, y, options?)` returns a `VectorSpring2`.
- `Motion.spring3(x, y, z, options?)` returns a `VectorSpring3`.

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

## Strands and cloth

| Constructor | Shape | Gravity Y | Drag | Stiffness |
| --- | --- | --- | --- | --- |
| `Motion.rope(options?)` | 8 segments, length 120 | 500 | 2 | 0 |
| `Motion.tail(options?)` | 8 segments, length 64 | 200 | 6 | 0.7 |
| `Motion.hair(options?)` | 6 segments, length 36 | 600 | 5 | 0.15 |
| `Motion.cloth(options?)` | 8 × 8 points, width and height 80 | 500 | 3 | — |

All shapes accept `gravityX` (default 0), `gravityY` (or `gravity`),
`drag` and `iterations` (default 8). Explicit `gravityY` wins.
Use `update(dt)`, `pause()` and `resume()` on the shape. Each shape uses
a [120 Hz clock](../fixed-step.md) with up to eight simulation ticks per
update. Moving pins interpolate between frame positions during those ticks.
Reading a pin returns its latest position, even when the frame is shorter
than one tick. A paused shape still accepts pin changes.

### MotionStrand

`StrandOptions` accepts positive `length`, positive integer `segments`,
and `stiffness` from 0 to 1. Stiffness pulls free points toward the
initial orientation while the root is pinned.

| Method | Behavior |
| --- | --- |
| `pin(x, y)` | First pin moves the whole strand. Subsequent pins move the root. |
| `reset(x, y)` | Restore the straight pose at the new root, clear velocity and reset timing. |
| `release()` | Free the root. A later pin attaches it again. |
| `position(i)` | Return x and y for point 1 through `segments + 1`. |
| `tip()` | Return the last point's x and y. |

### MotionCloth

`ClothOptions` accepts top-left `x` and `y` (both default to 0), positive
`width` and `height`, and integer `columns` and `rows` of at least 2.
The grid has horizontal, vertical and diagonal links. Its two top corners
start pinned.

- `pin(column, row, x, y)` places and fixes a point.
- `release(column, row)` frees a point.
- `position(column, row)` returns x and y. Both indices start at 1.

## Custom constraints

`Motion.constraints(options?) -> MotionConstraints` stores points and links for one
simulation. Point IDs are local to the graph. Keep the graph as long
as the effect is active and drop it when finished.

| `ConstraintOptions` | Default | Meaning |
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
