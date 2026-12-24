---
icon: lucide/layers
---

# Screens and scene management

Use `Screens` to organize a game into independent screens, such as a title
menu, playing area, pause overlay and game-over screen. A screen is a plain
table of optional callbacks. The stack manages visits and their cleanup while
your game controls LÖVE callbacks, rendering and simulation.

Inspired by [HUMP Gamestate](https://hump.readthedocs.io/en/latest/gamestate.html),
Screens works independently of other Tua helpers and Scene3D. The runtime is
bundled when referenced. Plain Lua projects can use `require("tuascreens")`.

## Start with one screen

```luau
local screens = Screens.new()

local title: Screen<> = {
  draw = function()
    love.graphics.print("Press Enter to play", 32, 32)
  end,
}

function love.load()
  screens:switch(title)
end

function love.update(dt: number)
  screens:update(dt)
end

function love.draw()
  screens:draw()
end

function love.quit()
  screens:close()
end
```

`Screen<>` describes a screen without entry arguments. Give a screen typed
parameters with `Screen<T...>`, such as `Screen<string, number>`. Tua checks
arguments passed to `switch` and `push` against the destination's entry hook.
Plain tables with typed callbacks also work. The screen contract is a read-only
view of those callbacks, so you can retain your own mutable game state separately.

## Switch, push and pop

| Method | Result |
| --- | --- |
| `switch(screen, ...)` | Replace the top visit or enter the first screen. Switching to the current screen restarts its visit. |
| `reset(screen, ...)` | Leave every visit from the top down and enter this screen, such as quitting to the title from a pause menu. |
| `push(screen, ...)` | Pause the top visit and place a fresh screen above it. |
| `pop()` | Leave the top visit and resume the previous one, if present. |
| `current()` | Return the current screen table or nil. |
| `depth()` | Return the number of active visits. |
| `destroy(screen)` | Dispose an initialized, inactive screen. It can initialize again on a subsequent visit. |
| `close()` | Leave all visits and destroy initialized screens in reverse initialization order. |

An empty stack can update and draw safely. Each stack owns its own visits and
initialization history. Use a separate screen table per independent instance
if its callbacks share mutable state. A single stack permits one active visit
of a given screen table at a time.

`switch` replaces only the top screen. When a pause menu covers the game,
`switch(title)` leaves the game open under the title. Use `reset(title)` to
leave both. `reset(game, round)` also restarts a game that is already open
below. Covered screens leave without resuming first.

## Give a screen its own controls

Create a player with [`input()`](input.md) and assign it to the screen's
`controls` field. Read actions through the local player so Tua can check the
names. The stack forwards button and wheel events and polls the player before
the screen updates. You only need to call `screens:update(dt)` in the game loop.

| When | What happens to the player |
| --- | --- |
| A screen opens | Forwarding starts. Keys already held count as held without generating a fresh press. |
| A menu covers the screen | By default, the player stops receiving events. Held values, taps, wheel movement and pointer deltas clear. |
| The menu closes | The player resumes from the current device state. Menu taps stay in the menu. |
| The screen leaves | The stack releases the player once no other screen in the stack uses it. |
| The stack closes | All its players detach. Independent global controls keep working. |

Leave `attach()`, `detach()`, event forwarding and polling to the stack for
these players. A screen can reuse its bindings on the next visit. Each player
can belong to one stack at a time. Keep [global shortcuts](#global-shortcuts)
on their own player so leaving a screen cannot disable them.

## Create a pause overlay

Run this as a LÖVE entry module. Escape opens the menu. Enter fires during
gameplay and resumes from the menu. The same Enter press never does both.

```luau
local screens = Screens.new()
local gameplay = input({
  controls = {
    pause = { "key:escape" },
    fire = { "key:return", "mouse:1" },
  },
})
local menu = input({
  controls = {
    resume = { "key:escape", "key:return" },
    quit = { "key:q" },
  },
})
local shots = 0
local title: Screen<> = {
  draw = function()
    love.graphics.print("Title", 32, 32)
  end,
}

local pause: Screen<> = {
  controls = menu,
  drawBelow = true,
  update = function(_dt: number)
    if menu:pressed("resume") then
      screens:pop()
    elseif menu:pressed("quit") then
      screens:reset(title)
    end
  end,
  draw = function()
    love.graphics.setColor(0, 0, 0, 0.65)
    love.graphics.rectangle("fill", 0, 0, love.graphics.getDimensions())
    love.graphics.setColor(1, 1, 1)
    love.graphics.print("Paused — Enter to resume, Q for title", 32, 64)
  end,
}

local game: Screen<number> = {
  controls = gameplay,
  enter = function(_visit: ScreenVisit, round: number)
    print("Playing round", round)
  end,
  update = function(_dt: number)
    if gameplay:pressed("pause") then
      screens:push(pause)
    elseif gameplay:pressed("fire") then
      shots += 1
    end
  end,
  draw = function()
    love.graphics.print(`Shots: {shots}`, 32, 32)
  end,
}

function love.load()
  screens:switch(game, 1)
end

function love.update(dt: number)
  screens:update(dt)
end

function love.draw()
  screens:draw()
end

function love.quit()
  screens:close()
end
```

### Choose what continues under a menu

By default only the top screen updates, draws and receives forwarded events.
Set the following properties to allow the screen immediately below it to
participate. Several adjacent overlays can opt in to the same behavior.

| Property | Dispatch order |
| --- | --- |
| `drawBelow = true` | Bottom to top, including the visible game beneath a pause menu. |
| `updateBelow = true` | Bottom to top, including background simulation. |
| `inputBelow = true` | Keep the screen below listening for input. Forward raw events from top to bottom. |

These settings are independent. For a translucent pause menu, use
`drawBelow` alone. For a HUD that lets the game continue, enable all three.
With only `updateBelow`, the game keeps simulating with neutral controls.
With only `inputBelow`, its player receives input but its `update` stays paused.
Every overlay between a screen and the top must allow input through.

`resize` always reaches every open screen, from bottom to top, because they
share one window. A game under a pause menu can update its layout before it is
drawn or resumed. A screen entered later should read the current size in
`enter`.

`focus` goes to the top screen, so a game that pauses when the window loses
focus is not asked to pause again while the pause menu is open. If a screen
tracks focus, for example to mute music, read `love.window.hasFocus()` in its
`resume` hook, since it may have missed a change while it was covered.

Transitions requested inside update, draw or event callbacks take effect
immediately and stop that dispatch before another screen receives it. A resize
still reaches the other screens that remain open. Return from the callback after
requesting a change if it uses visit-owned resources.
When gameplay is paused, its `update` is not called. The stack does not
accumulate elapsed time for covered screens.

### One press acts in one screen

A change ends the current frame for the stack. If the change happens before
`screens:update(dt)`, such as in a key event, the stack skips screen updates
on that call. The new or resumed screen first updates in the next frame, so the press that opened
it does not also count as `controls:pressed(...)` there. Text typed by that key
press is not sent to the new screen either.

The stack samples its players on entry, on resume and during a skipped
update so buffered taps cannot trigger the next screen.
A held button still reports `down()` on resume. Use `pressed()` for one-shot
actions. In tests, call `update` once after a change outside the update loop
before checking what the new screen does.

### Local multiplayer

Give the screen a list of players. Each keeps its own bindings and optional
joystick. A player shared by screens on one stack is polled once. Use
separate players for independent stacks.

```luau
local first = input({ controls = { jump = { "key:w" } } })
local second = input({ controls = { jump = { "key:up" } } })
local players: { ScreenInput } = { first, second }

local match: Screen<> = {
  controls = players,
  update = function(_dt: number)
    if first:pressed("jump") then
      print("Player one jumped")
    end
    if second:pressed("jump") then
      print("Player two jumped")
    end
  end,
}
```

You can also write `controls = { first, second }` directly. `ScreenInput`
describes the methods the stack needs. Use the original variables to query
each player's exact actions.

### Global shortcuts

For input that should work across every menu and scene, keep a separate
player in the host. Add the attach call to `love.load` and poll it before the
stack in `love.update`. This example toggles a debug display even while paused.

```luau
local screens = Screens.new()
local shortcuts = input({ controls = { debug = { "key:f3" } } })
local showDebug = false

function love.load()
  shortcuts:attach()
end

function love.update(dt: number)
  shortcuts:update()
  if shortcuts:pressed("debug") then
    showDebug = not showDebug
  end
  screens:update(dt)
end

function love.draw()
  screens:draw()
  if showDebug then
    love.graphics.print(`Open screens: {screens:depth()}`, 16, 16)
  end
end

function love.quit()
  screens:close()
  shortcuts:detach()
end
```

## Organize screens in files

Give each screen its own file once a game has more than one or two. The
[Screens example](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/screens)
uses this layout:

```text
src/
  main.tua          Registers the screens and forwards LÖVE callbacks
  flow.tua          Owns the stack and decides which screen comes next
  session.tua       Game data shared by the screens
  ui.tua            Shared text styles
  screens/
    title.tua       One file per screen
    game.tua
    pause.tua
    game_over.tua
```

Screens often lead to each other in a circle: the title opens the game, and the
game returns to the title. If their files require each other, the modules form
a cycle. Put the changes in one `flow` module and let every screen require that
module instead.

```luau title="src/flow.tua"
export type Routes = {
  title: Screen<>,
  game: Screen<number>,
}

local flow = {
  stack = Screens.new(),
  routes = nil :: Routes?,
}

local function routes(): Routes
  local current = flow.routes
  assert(current, "call flow.start before changing screens")
  return current
end

function flow.start(screens: Routes)
  flow.routes = screens
  flow.stack:switch(screens.title)
end

function flow.play(round: number)
  flow.stack:reset(routes().game, round)
end

function flow.toTitle()
  flow.stack:reset(routes().title)
end

return flow
```

A screen file returns one screen and says what should happen next. It does not
know which screen handles it.

```luau title="src/screens/title.tua"
local flow = require("flow")

local title: Screen<> = {
  draw = function()
    love.graphics.print("Press Enter to play", 32, 32)
  end,
  keypressed = function(key: string)
    if key == "return" then
      flow.play(1)
    end
  end,
}

return title
```

```luau title="src/screens/game.tua"
local flow = require("flow")

local game: Screen<number> = {
  enter = function(_visit: ScreenVisit, round: number)
    print("Playing round", round)
  end,
  keypressed = function(key: string)
    if key == "escape" then
      flow.toTitle()
    end
  end,
}

return game
```

The main file is the only one that requires the screens.

```luau title="src/main.tua"
local flow = require("flow")
local stack = flow.stack

function love.load()
  flow.start({
    title = require("screens.title"),
    game = require("screens.game"),
  })
end

function love.keypressed(key: string, scancode: string, repeated: boolean)
  if not repeated then
    stack:keypressed(key, scancode, repeated)
  end
end

function love.update(dt: number)
  stack:update(dt)
end

function love.draw()
  stack:draw()
end
```

Tua checks the whole path. A missing screen, a screen in the wrong slot, a
misspelled `flow` function and a wrong round argument are all errors.

This layout also suits [hot reload](../tooling/hot-reload.md). Saving a screen file or
`flow.tua` keeps the current visit open, while saving `main.tua` restarts the
game. A reload resets a file's `local` variables, so keep data that should
survive in a module table, such as `session.elapsed` in the example.

## Add a transition

A switch closes the old screen at once, so a transition cannot keep drawing it.
Take a picture of the stack just before the change instead. Then draw the new
screen over that picture, inside a mask, fade or slide.

```luau title="src/fade.tua"
local DURATION = 0.4

local fade = {
  progress = 1,
  picture = nil :: Canvas?,
}

function fade.start(stack: ScreenStack)
  local picture = love.graphics.newCanvas()
  love.graphics.push("all")
  love.graphics.setCanvas(picture)
  love.graphics.clear(love.graphics.getBackgroundColor())
  stack:draw()
  love.graphics.pop()
  fade.picture = picture
  fade.progress = 0
end

function fade.update(dt: number)
  fade.progress = math.min(1, fade.progress + dt / DURATION)
end

function fade.draw(stack: ScreenStack)
  stack:draw()
  local picture = fade.picture
  if picture and fade.progress < 1 then
    love.graphics.setColor(1, 1, 1, 1 - fade.progress)
    love.graphics.draw(picture)
    love.graphics.setColor(1, 1, 1)
  end
end

return fade
```

Call `fade.start(stack)` right before `switch` or `reset`, for example in a
`flow` module. Call `fade.update(dt)` and `fade.draw(stack)` in place of drawing
the stack in `love.update` and `love.draw`. The screens need no transition
code. The new screen updates and receives input while the transition plays.

The example keeps the pictures in `transition.tua` and one effect per file in
`src/transitions/`: a blob drawn with a stencil, a fade, a slide and a scissor
wipe. `flow.tua` picks the effect for each change. The runner reuses two
canvases, so rapid changes do not create new ones.

## Lifecycle and cleanup

| Callback | Called when |
| --- | --- |
| `init()` | Before the first visit, once per screen initialization and stack. |
| `enter(visit, ...)` | A new visit begins, with the destination arguments. |
| `pause(visit)` | A screen is about to be covered by a pushed screen. |
| `resume(visit)` | The covering screen leaves, or a push rolls back. |
| `leave(visit)` | A successful visit ends, before its cleanup functions run. |
| `destroy()` | The inactive screen is explicitly destroyed or its stack closes. |

Register visit-owned cleanup in `enter`. A visit calls its cleanup functions
in reverse registration order, including when entry fails partway through.
Each visit owns a [cleanup scope](scope.md) that its stack closes, so the
scope's rules apply. `visit:child()` returns a `Scope` for code that takes one,
and it closes with the visit. A visit has no `close` method.

```luau
local scores = store({ score = 0 })
local game: Screen<> = {
  enter = function(visit: ScreenVisit)
    visit:defer(scores:watch("score", function(value)
      print("Score", value)
    end))
  end,
}
```

This example unregisters the watcher on each exit. For a shared texture, sound,
or game world, register cleanup with whichever owner acquired it.

The stack does not pause sounds or timers. Use the `pause` and `resume` hooks
for that. For sounds, play a screen's cues on its own
[audio bus](audio/playback.md) and pause the bus while the screen is covered:

```luau
local audio = audioSystem({
  buses = {
    level = { volume = 1 },
  },
  cues = {
    hit = {
      source = sound("assets/hit.wav"),
      bus = "level",
    },
  },
})

local level: Screen<> = {
  pause = function(_visit: ScreenVisit)
    audio:pauseBus("level")
  end,
  resume = function(_visit: ScreenVisit)
    audio:resumeBus("level")
  end,
}
```

`visit:isClosed()` reports whether cleanup has started. Register cleanup while
the visit is open. A closed visit rejects new registrations. All registered
cleanup functions are attempted even when a callback raises an error. Closing
the stack twice is safe, and a closed stack rejects subsequent transitions.

### Leave before the next screen enters

By default, `switch` and `reset` enter the next screen before the current one
leaves, so a failed entry keeps the current screen running. Set
`leaveFirst = true` on a screen that must release something before the next
screen starts, such as a large level, or a timer group or audio bus that the
next screen also uses:

```luau
local timers = Timer.new()

local level: Screen<> = {
  leaveFirst = true,
  enter = function(visit: ScreenVisit)
    visit:defer(function()
      timers:clear()
    end)
    timers:every(2, function()
      print("spawn")
    end)
  end,
}
```

Every `switch` or `reset` away from `level` now runs its `leave` hook and
cleanup first. If the next screen then fails to enter, there is no going back:
the screen below resumes, or the stack becomes empty. For `reset`, one marked
visit makes every open visit leave first. `push` and `pop` do not change.

### Hook order and failure recovery

- A switch to a different screen initializes and enters the destination before
  leaving the current screen, unless the current screen sets `leaveFirst`.
  During preparation, `current()` still identifies
  the old top visit. If destination entry fails, its cleanup runs and the
  original visit stays active. After successful entry, an old-screen leave or
  cleanup error still completes the switch before the error is reported.
- A push pauses the previous screen, then initializes and enters the destination.
  If initialization or entry fails, the previous screen resumes.
- A reset enters the destination first, like a switch, then leaves the open
  visits from the top down. If entry fails, the stack stays as it was. When the
  destination is already open, or an open visit sets `leaveFirst`, every visit
  leaves first, and a failed entry leaves the stack empty.
- Popping a screen leaves and cleans it up, then resumes the previous screen.
- Switching to the current screen is a restart. Leave and clean up its original
  visit before entering again. If entry fails, the stack resumes the screen
  below or becomes empty.
- A successful initialization lasts until `destroy` or `close`. The stack holds
  a screen that has a `destroy` hook until then. Other screens can be collected
  once they leave and your game no longer uses them. If you build screens with a
  `destroy` hook for each visit, call `destroy(screen)` after they leave. A failed
  `init` attempts `destroy` so it can be retried. A failed `enter` closes that
  visit's cleanup functions without calling `leave`.
- Lifecycle and cleanup errors are reported to the caller after the required
  cleanup and recovery attempts. Transition requests and event dispatch from
  within lifecycle hooks or cleanup functions raise an error. Callbacks must
  finish synchronously.

## Forward LÖVE events

Screen-owned controls handle their events automatically. You can also
forward raw events to screen callbacks, for example to read click positions
or text input. The stack offers `keypressed`, `keyreleased`, `mousepressed`, `mousereleased`,
`mousemoved`, `wheelmoved`, `textinput`, `focus` and `resize`. Use the same
arguments supplied by LÖVE. Forward the callbacks your game uses, and handle
other events directly in the host. Screen callbacks are plain functions and
receive the corresponding event arguments without an implicit `self` argument.

The stack retains original screen tables and looks up callbacks on dispatch.
When [hot reload](../tooling/hot-reload.md) preserves a module table and replaces a callback,
subsequent dispatch can use the new function without entering a new visit.
Factory closures and private local state follow the existing hot-reload rules.
Save plain gameplay data with [typed save contracts](save-contracts.md) and
enter the appropriate screen after loading it.

## Try the example

Run [the Screens example](https://github.com/Kyonru/tua-lang/tree/main/examples/framework/screens)
to try a title menu, timed round, translucent pause overlay, restart and game-over
screen, each in its own file with its own controls. The [feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/screens.tua)
demonstrates a small typed stack without LÖVE rendering.

```sh
cd examples/framework/screens
tua build
love build
```
