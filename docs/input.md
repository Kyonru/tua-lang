---
icon: lucide/gamepad-2
---

# Input

`input({...})` creates a typed input player backed by
[Baton](https://github.com/tesselode/baton). It keeps Baton's polling model and
runtime behavior while Tua adds completion, checking, name-aware return types,
and zero-setup build integration.

Create the player once during setup, call `controls:update()` once near the
start of each `love.update`, then read values and edge states for that frame.
`pressed()` and `released()` report transitions observed by the most recent
poll; they are not an event queue independent of the update loop. For a
fixed-rate game, pass edges to the [FixedStep input buffer](fixed-step.md#preserve-input-between-ticks).

| Task | Start with… |
| --- | --- |
| Define actions and directional movement | [Controls and pairs](#controls-and-pairs) |
| Bind keyboard, mouse or controller inputs | [Source strings](#source-strings) |
| Track pointer movement for aiming | [Pointer position and movement](#pointer-position-and-movement) |
| Read the complete runtime surface | [Runtime API](#runtime-api) |

=== "Luau source"

    ```tua
    local controls = input({
      controls = {
        left = { "key:left", "key:a", "axis:leftx-" },
        right = { "key:right", "key:d", "axis:leftx+" },
        up = { "key:up", "key:w", "axis:lefty-" },
        down = { "key:down", "key:s", "axis:lefty+" },
        confirm = { "key:return", "button:a" },
      },
      pairs = {
        move = { "left", "right", "up", "down" },
      },
      deadzone = 0.25,
    })

    function love.update(dt: number)
      controls:update()

      local x, y = controls:get("move")
      if controls:pressed("confirm") then
        print("confirmed", x, y)
      end
    end
    ```

=== "Generated Lua"

    ```lua
    local __tua_input = require("baton").new
    local controls = __tua_input({
      controls = {
        left = { "key:left", "key:a", "axis:leftx-" },
        right = { "key:right", "key:d", "axis:leftx+" },
        up = { "key:up", "key:w", "axis:lefty-" },
        down = { "key:down", "key:s", "axis:lefty+" },
        confirm = { "key:return", "button:a" },
      },
      pairs = {
        move = { "left", "right", "up", "down" },
      },
      deadzone = 0.25,
    })

    function love.update(dt)
      controls:update()

      local x, y = controls:get("move")
      if controls:pressed("confirm") then
        print("confirmed", x, y)
      end
    end
    ```

**Feature tour.** The tour defines keyboard and controller bindings with named controls.
Open
[`input.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/input.tua).
See the [build and run instructions](examples.md#examplesfeatures).

```mermaid
flowchart LR
    Device["Keyboard / mouse / gamepad"] --> Poll["controls:update()"]
    Poll --> State["Frame's held values and edges"]
    State --> Game["Movement and actions"]
```

Poll once before reading the controls for the frame.

## Move a player and trigger an action

This standalone example combines continuous movement with a single action per
press. Put it in a LÖVE project's entry module. Hold WASD to move; press Space
to print a message. Movement uses `dt`, so the speed is measured in pixels per
second rather than pixels per frame.

```tua
local player = { x = 160, y = 120 }
local controls = input({
  controls = {
    left = { "key:a" },
    right = { "key:d" },
    up = { "key:w" },
    down = { "key:s" },
    interact = { "key:space" },
  },
  pairs = {
    move = { "left", "right", "up", "down" },
  },
})

function love.update(dt: number)
  controls:update()
  local x, y = controls:get("move")
  player.x = player.x + x * 180 * dt
  player.y = player.y + y * 180 * dt
  if controls:pressed("interact") then
    print("Interact at", player.x, player.y)
  end
end

function love.draw()
  love.graphics.circle("fill", player.x, player.y, 12)
end
```

Holding Space does not repeatedly trigger the action. Use `down("interact")`
instead if the action should run every frame while held. Merge these callbacks
with your existing update and draw functions when integrating the example.

## Controls And Pairs

Every key under `controls` becomes an exact input name. A control combines one
or more sources and returns a scalar value between 0 and 1:

```tua
local amount: number = controls:get("confirm")
```

Every key under `pairs` becomes an exact directional-pair name. The four
control names must be ordered left, right, up, down. A pair returns two values:

```tua
local x, y = controls:get("move") -- both inferred as number
```

Tua completes these names in pair declarations and in `get`, `getRaw`, `down`,
`pressed`, and `released` calls. Unknown static names and pair references are
reported before the game runs.

Name controls after player actions (`jump`, `confirm`, `move`) rather than
device details. A keyboard key and a controller button can then drive the same
action without changing gameplay code.

For an inspected development run, enable the **Input** category in the Runtime
Inspector to see the active device, bindings, and sampled control and pair
values. The monitor reads the current Baton player; it does not change input
polling or add instrumentation to game builds and packages. Short press and
release edges can occur between snapshots.

!!! warning "Pair order is significant"
    Baton calculates x and y from `{ left, right, up, down }`. Tua validates
    that exactly four known controls are present but does not reinterpret their
    order.

## Source Strings

Sources use Baton's `kind:value` format. Tua validates literal sources and
completes values from the configured LOVE 11.x API catalog. Invalid sources,
unknown control names in pairs, and invalid deadzones report `TL5008`.

| Source | Meaning | Example |
| --- | --- | --- |
| `key:<KeyConstant>` | Keyboard key | `"key:return"` |
| `sc:<Scancode>` | Layout-independent keyboard scancode | `"sc:w"` |
| `mouse:<button>` | Numeric mouse button | `"mouse:1"` |
| `axis:<axis><+|->` | Gamepad axis or numeric joystick axis direction | `"axis:leftx-"` |
| `button:<button>` | Gamepad button or numeric joystick button | `"button:a"` |
| `hat:<hat><direction>` | Numeric joystick hat and LOVE hat direction | `"hat:1u"` |

Keyboard and mouse sources work without a joystick. Axis, button, and hat
sources use the optional LOVE `Joystick` assigned in the configuration:

```tua
local joysticks = love.joystick.getJoysticks()

local controls = input({
  controls = {
    jump = { "key:space", "button:a" },
  },
  joystick = joysticks[1],
})
```

## Pointer Position And Movement

Set `pointer = true` to cache the mouse position once per input update:

```tua
local controls = input({
  controls = {
    fire = { "mouse:1", "button:rightshoulder" },
  },
  pointer = true,
})

function love.update(dt: number)
  controls:update()

  local mouseX, mouseY = controls:pointer()
  local mouseDX, mouseDY = controls:pointerDelta()
end
```

`pointer()` returns window coordinates in pixels. `pointerDelta()` returns the
change since the previous `update()`, with `0, 0` before the first update.
Mouse movement makes `getActiveDevice()` return `"kbm"`. Pointer tracking uses
one `love.mouse.getPosition()` call per update and does not allocate. When it
is disabled, input updates do not poll the mouse position; calling either
pointer method reports that tracking is not enabled.

Pointer coordinates are deliberately separate from directional pairs. This
keeps one stable meaning for `controls:get("aim")`: a normalized gamepad vector
in the `-1..1` range. For mouse aiming, convert the pointer through the active
camera and calculate the direction from the player or weapon position—the
input runtime cannot know that world-space origin.

```tua
local aimX, aimY = controls:get("aim")
if controls:getActiveDevice() == "kbm" then
  local mouseX, mouseY = controls:pointer()
  local worldX, worldY = camera:toWorld(mouseX, mouseY)
  aimX, aimY = worldX - player.x, worldY - player.y

  local length = math.sqrt(aimX * aimX + aimY * aimY)
  if length > 0 then
    aimX, aimY = aimX / length, aimY / length
  end
end
```

## Runtime API

| Method | Result |
| --- | --- |
| `update()` | Poll all sources and update frame state. |
| `get(name)` | Scalar control value or pair x and y after the deadzone. |
| `getRaw(name)` | Scalar control value or pair x and y before the deadzone. |
| `down(name)` | Whether the control or pair is held. |
| `pressed(name)` | Whether it became held during this update. |
| `released(name)` | Whether it stopped being held during this update. |
| `getActiveDevice()` | `"kbm"`, `"joy"`, or `"none"`. |
| `pointer()` | Cached mouse position as window-space x and y. Requires `pointer = true`. |
| `pointerDelta()` | Mouse movement since the previous update. Requires `pointer = true`. |

Call `update()` once near the start of each `love.update`. Separate `input`
instances are useful for local multiplayer or for keeping gameplay and menu
controls independent.

`deadzone` defaults to `0.5`. `squareDeadzone = true` applies the threshold to
each pair axis independently; the default radial deadzone uses the pair's
length.

## Builds And Overrides

`input({...})` lowers to an ordinary Baton constructor:

```lua
local __tua_input = require("baton").new
local controls = __tua_input({
  -- unchanged configuration
})
```

`tua build` writes the bundled MIT-licensed `baton.lua` only when generated Lua
requires it. A project-provided `src/baton.lua` is copied instead and is never
overwritten.

An explicit `input` binding also disables the helper for the remainder of that
file:

```tua
local input = require("project_input")
local controls = input({ controls = {} })
```

!!! info "Static configuration provides exact names"
    A table literal passed directly to `input` derives exact control names,
    pair names, completion, and scalar-versus-pair returns. Computed
    configurations remain valid through the generic `Input` type, but Tua does
    not execute Lua code to discover dynamic names.

## Common polling mistakes

- Call `update()` once per frame, before reading actions. Polling repeatedly can
  consume a press or release edge before gameplay code observes it.
- Use `pressed()` for one-time actions and `down()` for behavior that continues
  while the control is held.
- Keep pause-menu and gameplay input in separate players when they need
  independent bindings or update policies. Continue polling the menu while
  gameplay is paused.
- Enable `pointer = true` only when pointer samples are needed. Pointer methods
  return values cached by `update()`; they do not poll on demand.
