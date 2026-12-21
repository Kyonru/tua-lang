---
icon: lucide/arrow-right-left
---

# Migrate existing Lua code

Adopt Luau around existing singleton tables, mixins, timers and other engine services without replacing their runtime behavior.

[← Lua Interop overview](../lua-interop.md)

## Migrate Singleton Tables And Mixins {#migrate-singleton-tables-and-mixins}

Keep existing modules running while adding types at their public boundaries.
A Lua singleton returned by `require` already shares one runtime value; changing
its file extension does not require converting it to a class. Annotate stable
parameters and return shapes first, retaining dynamic vendor libraries as Lua.

When a singleton's hidden state makes tests or multiple game sessions difficult,
pass that state explicitly to a service function:

```tua title="src/counter.tua"
export type Counter = { value: number }

local function increment(counter: Counter, amount: number): number
  counter.value += amount
  return counter.value
end

return { increment = increment }
```

```tua title="src/main.tua"
local counters = require("counter")
type Counter = counters.Counter
local session: Counter = { value = 0 }
print(counters.increment(session, 1))
```

Use ordinary typed factories, shared prototypes and structural contracts
when instance identity or shared behavior is helpful. Keep independent
behaviors as explicit collaborators, or adapt unrelated objects to a
small typed record of functions. Call receiver methods with colon
syntax and preserve constructor/default evaluation order.
See [Objects and prototypes](../classes.md).

Before changing a legacy game's runtime, preserve its LOVE version and dependency
licenses, then compare the original and emitted application under the same
runtime. In particular, LOVE 0.10 and 11 use different color ranges; changing
source syntax does not upgrade those APIs. Keep LuaJIT-only `goto` code in `.lua`
modules. For loaders that require every directory entry, either filter for
`.lua` or set `emit_maps = false` in `tua.toml` so map sidecars are not treated as
modules. This trades source-mapped errors for compatibility with that loader.

## Keep Existing Timers And Engine Services {#keep-existing-timers-and-engine-services}

The porting trials used different timer APIs. HUMP returns handles from
`timer:after(delay, action)`; BYTEPATH's EnhancedTimer also accepts a leading
string tag. Anchor-style tagged timers use another argument order. Preserve the
installed library's calling convention and update/cancellation behavior when
adding types; renaming a file does not make those APIs interchangeable.

For HUMP's instance API, copy `examples/type-libraries/hump/timer.lua` into your
project's `types/hump` directory and configure:

```toml
[[type_libraries]]
path = "types/hump"
declaration_prefix = "hump"
runtime_prefix = "libraries.hump"
```

Keep the real HUMP runtime at `src/libraries/hump/timer.lua`, including its
license. The declaration file covers `new`, instance `update`, `after`, `every`,
`during`, `cancel` and `clear`; it is not a runtime implementation or a complete
contract for tweening, scripts, module-level forwarding or custom extensions.

```tua
local Timer = require("libraries.hump.timer")
local timer = Timer.new()
local handle = timer:after(0.5, function()
  print("ready")
end)
timer:during(1, function(dt, remaining)
  print(dt, remaining) -- both parameters infer number
end)
-- In your update callback: timer:update(dt)
-- Cancel pending work with: timer:cancel(handle)
```

When game code should not depend on a vendor timer, copy the small
`examples/features/src/timer_services.tua` adapter. It exposes typed `after` and
`update` functions and returns a cancellation closure, keeping the vendor's
handle inside the adapter. Inject that `Scheduler` service into gameplay code
instead of reading a global timer. The adapter binds the receiver, so use
`scheduler.after(...)` and `scheduler.update(dt)` with dots. Call `update` exactly
once per frame for each timer; adding an adapter must not introduce a second
update loop. Cancel outstanding work when its owning entity or scene exits.

Use the same boundary for other dynamic engine services: define a small record
of functions the game actually calls, bind the engine receiver in one adapter,
and pass that record explicitly. Keep dynamic mixin installation and vendor
runtime code on the Lua side. This gives completion and checked arguments
without inventing inheritance relationships between unrelated objects.
