---
icon: lucide/flame
---

# Hot Reload

`tua dev` builds the project, starts LOVE on the output, and keeps both in
sync: every time you save, it rebuilds and the running game picks up the new
code without restarting.

```bash
tua dev
```

```text
watching src/**/*
initial build: built 6 file(s)
dev: started love build
changed 1 file(s)
rebuild: rebuilt 1 file(s)
dev: sent reload 2 to the game
[tua dev] reloaded enemy
```

In VS Code, run **Tua: Run LOVE Project With Hot Reload**, or use its flame
button in a Tua editor's title bar. It runs `tua dev` in a task with the
`tua.love.command` executable.

`tua dev` looks for `love` on `PATH`, then `/Applications/love.app` on macOS.
Set `TUA_LOVE` or pass `--love PATH` to use another executable. Closing the
game ends `tua dev`.

## What Reloads

| You change | The game |
| --- | --- |
| A module loaded with `require` | Swaps in the new code and keeps running. |
| A shader loaded by a module | Compiles it first, then reloads its loading modules even when their Lua is unchanged. |
| A source that builds to `main.lua` or `conf.lua` | Restarts, since its top-level code sets the game up. |
| A file with errors | Keeps running the last good build; `tua dev` prints the diagnostics. |
| An image or other file loaded through an [`Assets` manager](../features/resources.md#reload-and-inspect) | The manager loads it again and counts a revision for the game to act on, as in [reshaping terrain](../features/experimental-3d/surfaces.md#reshape-the-ground-while-the-game-runs). |
| A [level](../features/levels/authoring.md) manifest, LDtk file or painted map | The importer bakes the level module again, and the module reloads. `level.placed` and `level:placements` serve the new placements; the game places them again when it next reads them. |

Modules first required in `love.load` or during gameplay are tracked when the
Lua file is loaded, so their first edit can reload immediately.

A module reload runs the new file and copies its functions into the table the
game already has. Code that holds the module table and objects that look up
methods on its preserved prototypes use the updated functions. Values already in the
table, such as `M.score` or a cached list, are kept, so the game's state
survives the edit.

Nested exported prototypes retain their table identity, so
instances constructed after a reload participate in later reloads too.
Constructor functions may call private local helpers: function-valued upvalues
are followed when rebinding preserved prototype tables, with cycles handled safely.
This does not preserve arbitrary private local state.

Changed constructor logic applies to newly constructed objects. Existing objects
keep their state. Code that stored a method function directly keeps using that
function until it looks the method up again.

!!! warning "Keep state where reloading can see it"
    The new functions run with the new file's local variables. A module-level
    `local enemies = {}` starts empty again after a reload, while
    `M.enemies = {}` keeps its contents. Keep state that should survive edits in
    module tables, a [store](../features/stores.md), or your game objects.

A module that returns a function rather than a table is replaced; callers that
already captured the old function keep it until they look it up again.

## Shader Edits

Saving a shader referenced by `shader "path.glsl"` or a literal
`love.graphics.newShader("path.glsl")` reloads the loaded modules that use it.
The runtime compiles the changed source inside the running LOVE process first.
A compilation error appears in the console and overlay, while the last working
shader and game keep running. Saving a fix retries the reload. Shaders loaded
by `main.lua` or `conf.lua` trigger a restart only after successful validation.

As with code reloads, module-level local state resets. Shader objects exported
in module tables are replaced; callers that cached the old object directly
keep that object, so look up the module's shader or call its drawing function.
Dynamic filenames and assets outside the copied source tree are not tracked.

For an independently managed shader collection, use the built-in
[`ShaderScan` module](shaders.md). Call `scanner:update(dt)` from `love.update`;
it watches the shader and its included files, replaces `scanner.s.<name>` only
after a successful compile, and leaves the previous shader in place on errors.
This watcher reads tracked shader contents every 250 ms and works without
`tua dev`.

## Errors While Playing

An error in `love.update` or `love.draw`, including one introduced by a
reload, does not end the session. The game pauses, shows the message and
stack trace in a red bar, and resumes after you save a fix. Errors in other
callbacks use LOVE's normal error screen.

## How It Works

After each error-free build, `tua dev` writes `tuahotreload.lua` into the
output, adds a same-line preparation hook and appends `require("tuahotreload").install()` to the end of
`main.lua`, and rewrites `.tuahotreload`. A `main.lua` that ends with `return`, for example
to hand its state to a replay test, gets the install call on that line, just before the
`return`. The game checks that file a few
times a second and compares each loaded module's source with what it last
loaded. The signal also carries the full shader dependency map, so a game
that misses an intermediate generation still detects shader edits. Both hooks preserve existing source-map line numbers.

`tua build` and `tua package` regenerate `main.lua` without the hook, so a
leftover `tuahotreload.lua` in the output is never loaded, and packages never
include it.
