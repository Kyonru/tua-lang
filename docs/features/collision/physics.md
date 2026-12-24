---
icon: lucide/orbit
---

# Native rigid bodies

`Physics` wraps a stock LÖVE physics world with named collision layers,
typed fixtures and owners, and safe contact delivery after a simulation
step. Native bodies, shapes, joints, velocities, forces, restitution and
friction are still LÖVE objects.

## Make a falling circle

```luau
type Layer = "ball" | "ground" | "trigger"
type Owner = { name: string }

local options: PhysicsOptions<Layer, Owner> = {
  layers = { "ball", "ground", "trigger" },
  gravityY = 420,
}
local physics = Physics.new(options)
local body = love.physics.newBody(physics.native, 80, 20, "dynamic")
local fixture = love.physics.newFixture(body, love.physics.newCircleShape(12))
local ball = physics:register(fixture, {
  layer = "ball",
  owner = { name = "ball" },
  collidesWith = { "ground", "trigger" },
})
ball.fixture:setRestitution(0.4)

local clock = FixedStep.new(120)
local contacts: { PhysicsContact<Layer, Owner> } = {}

local function tick(dt: number)
  for _, event in ipairs(physics:step(dt, contacts)) do
    print(event.kind, event.a.owner.name, event.b.owner.name)
  end
end

function love.update(dt: number)
  clock:update(dt, tick)
end

function love.quit()
  physics:close()
end
```

Create ground and other fixtures with the ordinary `love.physics` API.
Register each fixture that should have typed contact data. A body may hold
multiple registered fixtures.

## Connect bodies with joints

Create both bodies in `physics.native`. Pass their **world-space** anchor
coordinates to the native joint constructor. Each call to `physics:step`
advances the joints with the bodies. You only register fixtures that need
typed contacts.

| What you need | LÖVE constructor | How it moves |
| --- | --- | --- |
| Pendulum or spring | `newDistanceJoint` | Maintains or restores a chosen distance |
| Door or lever | `newRevoluteJoint` | Rotates around a pivot, with optional angle limits and a motor |
| Sliding piston | `newPrismaticJoint` | Moves along one axis |
| Tether with slack | `newRopeJoint` | Limits the maximum separation |
| Wheel suspension | `newWheelJoint` | Combines rotation and a sprung travel axis |

### Make a physical spring

Run this during setup with the `physics` world above. The anchors start
110 pixels apart. A shorter resting length pulls the bob upward.

```tua
local anchor = love.physics.newBody(physics.native, 600, 126, "static")
local bob = love.physics.newBody(physics.native, 600, 236, "dynamic")
love.physics.newFixture(bob, love.physics.newCircleShape(21))

local joint = love.physics.newDistanceJoint(anchor, bob, 600, 126, 600, 236, false)
joint:setLength(80)
joint:setFrequency(3)
joint:setDampingRatio(0.5)
```

In LÖVE 11, a frequency of zero keeps the distance rigid. A positive
frequency sets the spring response in Hz. A damping ratio of 0.5 lets
the bob oscillate. Gravity can pull it below the resting length.
The final `false` disables collisions between the two connected bodies.

Try **S** in the [physics workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/physics)
to switch the joint between rigid and elastic. Push with **A** or **D**,
then press **F1** to see both joint anchors and fixture outlines.

![Spring and pendulum anchors highlighted in orange during a native replay](../../assets/examples/physics-workshop.png)

For recoil, camera movement and other effects that only change a value,
use a standalone [motion spring](../motion/springs.md).

### Limit a hinge

This lever starts with its pivot 40 pixels to the left of its center.
The angle limits are in radians relative to the initial angle.

```tua
local post = love.physics.newBody(physics.native, 160, 120, "static")
local lever = love.physics.newBody(physics.native, 200, 120, "dynamic")
love.physics.newFixture(lever, love.physics.newRectangleShape(80, 12))

local hinge = love.physics.newRevoluteJoint(post, lever, 160, 120, false)
hinge:setLimits(-math.pi / 4, math.pi / 4)
hinge:setLimitsEnabled(true)
```

Call `hinge:destroy()` to disconnect the bodies while keeping both alive.
During a locked callback, queue this with `physics:defer`.

## Layers and ownership

LÖVE has 16 native category slots. Names in `options.layers` assign those
slots in order. Registering a fixture sets its category to its layer,
and `collidesWith` selects the allowed categories. An omitted list uses
the native all-category mask; an empty list selects none. The native
group index is retained. Both fixtures' masks participate in native
contact filtering, and matching nonzero native groups keep their normal
Box2D precedence.

Use `sensor = true` on a registration to make a trigger. The native
fixture's existing sensor flag is retained when the option is omitted.

`physics:remove(collider)` unregisters and destroys the fixture. It
does not destroy the owning body. Use `physics:destroyBody(body)`
to unregister all its fixtures and destroy the body and its attached
joints. A direct native destruction is pruned on the next step or
inspection. `physics:close()` destroys the owned world.

## Contacts

Begin/end contact callbacks run inside the locked Box2D world. Tua
collects typed `enter` and `exit` records containing the two registered
fixture handles and a sensor flag. A call to `physics:step(dt, out?)`
returns the records after the native world unlocks. Native contact ordering
is the engine's order. Removal cancels registration and does not synthesize
an exit event.

For callback-style processing, set `options.onContact` to a typed
function. It receives those same event records after the step, before
deferred tasks run. You can safely destroy bodies from the returned events
or the post-step callback.

For native contact decisions such as one-way surfaces,
`options.preSolve(a, b, contact)` receives the live native `Contact`
inside the locked update. Change contact properties there, and use
`physics:defer(function() ... end)` for body/fixture mutations. Deferred
tasks run after the native update and post-step events. Do not retain the
native `Contact` beyond the callback. Calling `defer` outside a step runs
the task immediately.

The integration owns the native world's callbacks and stepping. Use
`physics:step` once per fixed tick; keep access to `physics.native` for
native bodies, fixtures and joints.

## Inspect and draw

`physics:inspect()` reports the registered fixture, native body and
joint counts. Call `physics:drawDebug()` in LÖVE's draw callback to
draw registered circle, polygon, edge and chain shapes. Orange dots mark
joint anchors for every joint in the world, including joints on bodies
without registered fixtures. A line joins separated anchors. A hinge
with coincident anchors appears as one dot.

Source: [physics workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/physics).
See the [API reference](reference.md) for signatures.
