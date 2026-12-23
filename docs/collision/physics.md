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
draw registered circle, polygon, edge and chain shapes.

Source: [physics workshop](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/physics).
See the [API reference](reference.md) for signatures.
