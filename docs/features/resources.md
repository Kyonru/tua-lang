---
icon: lucide/folder-open
---

# Typed resources

Use `Assets` to load images, fonts, sounds, shaders and videos on demand from
your LÖVE project's asset directories. The compiler derives the directory tree
from the project, so completion and type checking work without a generated
asset list. Completion inside `Assets.new("")` lists the directories with
assets. Go to Definition on a file member opens the underlying asset.
Renaming a file within its folder in the editor updates the member reads whose
names change; after a move to another folder, the type checker reports the
reads to fix.

## Load an asset

Given this source directory:

```text
src/
  assets/
    sprites/player.png
    fonts/manrope.ttf
    sounds/jump.wav
```

```luau
local assets = Assets.new("assets")
local player = assets.sprites.player -- Image
local title = assets.fonts.manrope(24) -- Font
local jump = assets.sounds.jump -- Source
```

Creating the manager scans directory names. Reading a file member loads the
resource the first time its owner needs it. Subsequent reads reuse it. The
optional runtime is bundled when referenced.

| File type | Value |
| --- | --- |
| PNG, JPEG, BMP, TGA, HDR, EXR, PIC | `Image` |
| TTF, OTF | `(size: number) -> Font` |
| WAV, FLAC, OGG, MP3 | `Source` (OGG and MP3 stream by default) |
| GLSL, FRAG, FS, VERT, VS | `Shader` |
| OGV, OGM | `Video` |

A unique filename stem becomes the field name. If two files have the same
stem, use their full filenames, such as `assets["player.png"]` and
`assets["player.jpg"]`. Names with punctuation use bracket access. A file
whose stem matches a directory, full filename or manager method uses its full
filename. A directory named like a manager method uses a trailing slash,
for example `assets["close/"]`.

Mistakes with these names report `TL5013` and say what to write instead: the
full filenames for an ambiguous stem, the members a folder has, or the
directories `Assets.new` accepts.

Pass a literal source-relative directory to `Assets.new` for a checked tree.
For a directory selected at runtime or one without supported files, use
`Assets.open(directory)` and the explicit path methods. Paths cannot
traverse above the manager's root. Supported resource files materialized
under the source root by [asset pipelines](../tooling/asset-pipelines/index.md) can also appear
in the typed directory tree. Projects that use the manager retain generated
model textures so those directory members are available in the package.

## Own resources for a screen

Create a single manager for a group of screens, then give each screen's
[cleanup scope](scope.md) its own view.

```luau
local assets = Assets.new("assets")
local first = Scope.new()
local second = Scope.new()
local a = assets:scope(first, "Title")
local b = assets:scope(second, "Gameplay")

assert(a.sprites.player == b.sprites.player)
assert(a.fonts.manrope(24) == b.fonts.manrope(24))
assert(a.sounds.jump ~= b.sounds.jump)

first:close()
-- Gameplay still owns its image, font and sound.
second:close()
assets:close()
```

Within one manager, images and fonts with the same path and parameters share
an object. Sounds clone a source prototype for each owner, so playback state
is independent. Shaders and videos also have separate instances per owner.
If a single owner needs simultaneous playback of the same sound, clone its
source and arrange cleanup for that clone.

Every view holds the resources it accesses until its scope or view closes.
The last holder releases the resource. Closing the manager closes every view.
Keep a view open for as long as code uses any handle it obtained. A retained
Lua reference does not extend resource ownership. Close a root manager when
the game no longer needs it.

With [Screens](screens.md), pass `visit:child()` to `assets:scope()` inside
the screen's enter hook. The visit closes the child automatically.

## Preload between frames

A loading screen can load a named list into the destination's owner, a few
items per frame.

```luau
local assets = Assets.new("assets")
local owner = Scope.new()
local level = assets:scope(owner, "Level two")
local job = level:preload("Level two", {
  "sprites/player.png",
  { path = "fonts/manrope.ttf", size = 24 },
  "sounds/jump.wav",
})

function love.update(_dt: number)
  job:update(0.002, 1)
  if job.done and job.failed == 0 and not job.cancelled then
    -- The destination can use its already loaded resources.
  end
end

function love.draw()
  love.graphics.print(string.format("%d%%", job.progress * 100), 20, 20)
end
```

The time budget is in seconds. One load is indivisible and can exceed the
budget. At least one pending item is attempted per update, even with a zero
budget. The optional item limit also bounds the number of attempts. Without
either argument, the job attempts one item.

| Job member | Purpose |
| --- | --- |
| `name`, `total`, `completed`, `progress` | Label, number of items, attempts, and fraction attempted |
| `done`, `failed`, `cancelled` | Completion, error count and cancellation state |
| `currentPath`, `slowestPath`, `slowestSeconds` | Identify expensive files |
| `errors` | Failed paths with error messages |
| `cancel()` | Stop future attempts, retain resources already held |
| `retry()` | Try unfinished and failed entries again, keep successes |

Closing the owner releases successfully loaded resources. An unfinished job
cancels when it next updates after the view closes.

## Extend loading

Use the explicit path API for dynamic lookup or custom loaders. A custom
loader returns the type that the compiler infers from its function.

```luau
local assets = Assets.new("assets")
local data: string = assets:load("config.txt", function(path: string): string
  local content = love.filesystem.read(path)
  return content or ""
end)
```

Cache identity includes the loader, full path, and scalar arguments. Reuse the
same function when sharing custom assets. Custom values with a `release`
method are released on the last owner. Processors run after loading built-in
resources, for example `Assets.new("assets", { processors = { image =
function(image) image:setFilter("nearest") end } })`. The processor is shared
across the manager's scopes. Loaders and processors run synchronously inside
the game.

## Reload and inspect

During [hot reload](../tooling/hot-reload.md), the manager checks loaded files for edits.
`assets:reload(path)` can also request replacement explicitly. A failed
replacement keeps the preceding resources and returns `false, message`.
A successful replacement may also return a cleanup error if releasing an old
handle fails. It clears cached member reads and increments `assets:revision()`. Re-read members after
a revision changes. Code holding a raw handle should refresh that reference
before using it again.

Call `assets:inspect()` for loaded record IDs, paths, loader kinds, parameters,
owner count and names, and sharing mode. In the editor's
[Runtime Inspector](../tooling/debugging/inspector.md), select **Resource managers**
to sample this information during a game run.

| Manager method | Result |
| --- | --- |
| `scope(owner, label?)` | Typed view tied to a cleanup scope |
| `get(path, size?)` | Dynamic built-in resource (font needs size) |
| `load(path, loader, ...args)` | Typed custom resource |
| `preload(name, items)` | Frame-budgeted job |
| `reload(path)` | Success and optional error |
| `revision()` | Successful replacement counter |
| `inspect(limit?)` | Loaded resource records, optionally sampled |
| `close()`, `isClosed()` | Release ownership and query its state |

In plain Lua, use `local Assets = require("tuaassets")` when the runtime
has been included. `Assets` is available in Tua's LÖVE targets.

## Try it

The [resources example](../getting-started/examples.md) gives each screen its own view with
`visit:child()`. A second screen loads its files over the first with a
progress bar, shares the image and font sizes the first already holds, plays
its own copy of a sound, and releases its own resources when it closes.

```bash
cd examples/framework/resources
tua build
love build
```
