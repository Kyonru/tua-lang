---
icon: lucide/package
---

# Shaders

Tua analyzes LÖVE shaders, validates GLSL with a configured compiler and helps you edit their game-side bindings. Use this page to load, validate, reload and preload shaders in a game. To create visual effects with nodes and wires, follow the [Shader Graph feature guide](../features/shader-graph/index.md).

| Task | Tool |
| --- | --- |
| Load an existing shader | `shader "path.glsl"` or `love.graphics.newShader("path.glsl")` |
| Check uniform names and values | `tua check` and [uniform editing](lsp/shaders.md#shader-uniform-editing) |
| Compile and diagnose GLSL | [Shader compilation diagnostics](lsp/shaders.md#shader-compilation-diagnostics) |
| Create and preview effects visually | [Shader Graph](../features/shader-graph/index.md) |
| Expand includes and reload edited files in the game | [ShaderScan](#split-shader-source-across-files) |
| Load shaders across several frames | [Preload shaders](#preload-shaders-for-a-loading-screen) |

Tua validates literal `love.graphics.newShader` calls in ordinary `.lua` files as well as typed sources, including shader files and inline sources from LuaJIT bodies and modules with a paired declaration. See [shader uniform checks](../luau-and-lua/language/love.md#love-assets-and-callbacks) for static analysis boundaries.

## Split shader source across files

LÖVE does not expand GLSL `#include` directives itself. The opt-in
`ShaderScan` module expands them before passing the code to LÖVE:

```tua
local shaders = ShaderScan.new()

function love.load()
  shaders:load_shader("water", "shaders/water.glsl")
end

function love.update(dt)
  shaders:update(dt)
end

function love.draw()
  local water = shaders.s.water
  if not water then
    return
  end
  love.graphics.setShader(water)
  love.graphics.rectangle("fill", 0, 0, 800, 600)
  love.graphics.setShader()
end
```

Use paths relative to the running LÖVE game root. With `source = "src"` and
`out = "build"`, `src/shaders/water.glsl` is copied to
`build/shaders/water.glsl`; both `load_shader` and `#include` use
`"shaders/..."`. A source path such as `"src/shaders/water.glsl"` exists while
editing but does not exist inside the built game. ShaderScan suggests the
build-relative path when it finds that file at runtime.

Tua also reports
`TL2019` on a literal `load_shader` path when the file exists under the
configured source root but the literal path will disappear after build. The
diagnostic names the path to use. Dynamic paths cannot be checked this way.

For scoped logging, pass an optional logger when creating the scanner.

```tua
local shaders = ShaderScan.new(Log.scope("shaders"))
```

The scanner sends automatic reload successes, reload or preload errors,
callback errors and missing-uniform warnings to that logger. It uses the
configured log levels and destinations. The no-argument constructor and
the standalone `ShaderScan.safe_send` retain their standard console
messages. See [game logs](debugging/logging/index.md).

### Share code with includes

With the project layout below, the loader uses `"shaders/water.glsl"`.

```text
src/
  main.tua
  shaders/
    water.glsl
    lib/
      noise.glsl
```

Here is a simple shared offset function, which other shaders can also include.

```glsl
// shaders/lib/noise.glsl
vec2 noise(vec2 uv)
{
    return vec2(sin(uv.y * 20.0) * 0.01, 0.0);
}
```

```glsl
// shaders/water.glsl
#include "shaders/lib/noise.glsl"

vec4 effect(vec4 color, Image texture, vec2 uv, vec2 pixel) {
    return Texel(texture, uv + noise(uv)) * color;
}
```

Included files are expanded once per shader. This makes shared includes and
cycles finite and prevents a shared declaration from being duplicated. If an
include is missing or escapes the game root, the load error shows the
including file and line. LÖVE compiler errors are mapped from the expanded
source back to the original included file and line.

`ShaderScan` is a built-in module: using it in Tua adds its runtime to the
project build. The implementation is independent and follows the feature ideas
of the [MIT-licensed LÖVE ShaderScan project](https://github.com/idbrii/love-shaderscan).
The [feature-tour example](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/shaders.tua)
shows the loading, update, and drawing flow with a bundled shader asset.
The scanner and its `s` collection keep their method and `Shader` lookup types
when exported from a Tua module. A lookup can be `nil` before its first
successful load, so check it before drawing.

### Reload a shader during development

Call `shaders:update(dt)` from `love.update` to poll the shader and its includes
for edits. A successful compile replaces `shaders.s.water`; a compile failure
keeps the previous shader active and prints a source-mapped error. Use the
shader through `shaders.s.<name>` so drawing code sees the replacement rather
than a shader value cached before the edit. Polling checks file contents every
250 ms and does not require `tua dev`.

### Restore uniforms after a reload

Set `scanner.on_compiled` before loading when a shader needs textures or
uniforms restored. The callback receives `(name: string, path: string,
shader: Shader, previous: Shader | nil)` after compilation succeeds but before
`scanner.s[name]` changes. `previous` is `nil` on the first successful load;
on reload it is the still-active shader. For a shader declaring `time` and
`noiseTexture`, the following partial example assumes a loaded noise image:

```tua
local shaders = ShaderScan.new()
local elapsed = 0
shaders.on_compiled = function(
  name: string,
  path: string,
  replacement: Shader,
  previous: Shader | nil
)
  if name == "water" then
    replacement:send("time", elapsed)
    replacement:send("noiseTexture", noiseTexture)
  end
end
shaders:load_shader("water", "shaders/water.glsl")
```

The callback runs for both direct `load_shader` calls and successful automatic
reloads. If it throws, ShaderScan releases the new candidate and keeps the
last working shader active. A direct load reports the error to its caller;
an automatic reload prints it once. An automatic retry occurs when the shader
or an included file changes again. Fixing setup state without editing a file
requires another explicit `load_shader` call. A successful replacement releases
the previous shader after the callback returns.

The callback's return value does not affect activation.

If the first load fails during development, catch the load error so the game
continues to call `update`. The scanner remembers the failed shader and retries
when its file or an included file changes:

```tua
local ok, message = pcall(function()
  shaders:load_shader("water", "shaders/water.glsl")
end)
if not ok then
  print(message)
end
```

## Preload shaders for a loading screen

Synchronous `load_shader(name, path)` remains available. To spread a named list
across frames, call `scanner:preload(entries, on_progress?, on_complete?)` and
keep calling `scanner:update(dt)`. Each entry is `{ name = "...", path = "..." }`.
The returned job has these fields:

| Field | Meaning |
| --- | --- |
| `total` | Number of entries submitted. |
| `completed` | Entries attempted; always `successful + failed`. |
| `successful`, `failed` | Compile and setup results. |
| `current_name`, `current_path` | First queued entry before the first update, then the most recently attempted entry. |
| `errors` | `{ name, path, message }` for each failed entry, including source mapped include and compiler errors. |
| `done`, `cancelled` | Whether the job ended, and whether it ended by cancellation. |

`on_progress(job)` runs after each attempt. `on_complete(job)` runs exactly once
after the last entry, after `job:cancel()`, or immediately for an empty list.
Progress or completion callback errors are printed and do not change shader
results or counts. Only one preload job can run per scanner; starting another
before the first finishes raises an error. Empty names or paths and duplicate
names are rejected when the list is submitted.

For a complete loading screen with progress, error display, retry, and a
transition into gameplay, see
[`examples/features/src/shader_preload.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/shader_preload.tua).
Wire it into a LÖVE entry point like this:

```tua
local Loading = require("shader_preload")
local screen = Loading.begin()

function love.update(dt)
  screen.update(dt)
end

function love.draw()
  screen.draw()
end

function love.keypressed(key)
  if key == "r" then
    screen.retry()
  end
  if key == "escape" then
    screen.cancel()
  end
end
```

### Progress, errors and cancellation

Each `update` call attempts at most one queued shader. A failure is recorded in
`job.errors`, and later entries still run. The scanner uses the same include
expansion, source mapped diagnostics, and `on_compiled` callback as direct
loads. Successfully preloaded shaders are immediately available through
`scanner.s[name]` and continue to hot reload after the job ends. A failed job
keeps its final counts; start a new job after fixing a shader to retry it.

`job:cancel()` skips entries not yet attempted and preserves completed shaders.
Outside a compilation it notifies completion immediately. If called from
`on_compiled` during a compilation, it waits for that entry's result and
progress notification before completing. `cancelled` is true when entries were
skipped; cancelling after the final entry has completed leaves it false.

It cannot interrupt a GPU compilation on the main thread. There is no per-frame time
budget: limiting the queue to one compilation per `update` lets the game draw
between entries, but a single GPU compilation can still stall that frame.

Some shaders also incur a separate first-draw GPU cost; ShaderScan does not
warm them up by drawing, so a game that needs that can render with the compiled
shader during its loading phase.

Tua expands includes for the shared shader index. Uniforms
declared in included files participate in `Shader:send` diagnostics, completion,
hover, go to definition, and LOVE-backed shader validation. Diagnostics and
definitions retain the included file's original path and line. This analysis
also applies to shaders loaded through the built-in `shader` helper and
`love.graphics.newShader` when the shader is inside a configured asset root.

## Optional uniforms

For a uniform that can be optimized out or vary by renderer, use
`ShaderScan.safe_send`:

```tua
ShaderScan.safe_send(water, "desktopOnlyGlow", glow)
```

It calls `Shader:hasUniform` first, skips the send if the uniform is absent,
and prints one warning per shader and uniform name. It returns `true` after a
send and `false` when it skips. For required uniforms, use `:send` so Tua can
report misspellings and incompatible values.

## Shader Graph reference links

The graph documentation now lives under [Shader Graph](../features/shader-graph/index.md) in Features. Expand this index to find a specific workflow.

??? info "Build and edit a graph"

    - <span id="edit-values-and-expose-parameters"></span>[Edit values and expose parameters](../features/shader-graph/editing.md#edit-values-and-expose-parameters)
    - <span id="use-the-parameters-declared-in-your-shader"></span>[Use the parameters declared in your shader](../features/shader-graph/editing.md#use-the-parameters-declared-in-your-shader)
    - <span id="use-love-inputs"></span>[Use LÖVE inputs](../features/shader-graph/editing.md#use-love-inputs)
    - <span id="connect-typed-sockets"></span>[Connect typed sockets](../features/shader-graph/editing.md#connect-typed-sockets)
    - <span id="place-a-draft-and-preview-its-glsl"></span>[Place a draft and preview its GLSL](../features/shader-graph/editing.md#place-a-draft-and-preview-its-glsl)
    - <span id="add-nodes-and-reuse-a-subgraph"></span>[Add nodes and reuse a subgraph](../features/shader-graph/editing.md#add-nodes-and-reuse-a-subgraph)
    - <span id="insert-a-node-on-a-wire"></span>[Insert a node on a wire](../features/shader-graph/editing.md#insert-a-node-on-a-wire)
    - <span id="rewire-an-operation"></span>[Rewire an operation](../features/shader-graph/editing.md#rewire-an-operation)
    - <span id="rename-a-glsl-variable"></span>[Rename a GLSL variable](../features/shader-graph/editing.md#rename-a-glsl-variable)
    - <span id="copy-a-wired-selection"></span>[Copy a wired selection](../features/shader-graph/editing.md#copy-a-wired-selection)
    - <span id="remove-nodes-and-wires"></span>[Remove nodes and wires](../features/shader-graph/editing.md#remove-nodes-and-wires)
    - <span id="build-and-reuse-a-named-vector"></span>[Build and reuse a named vector](../features/shader-graph/editing.md#build-and-reuse-a-named-vector)

??? info "Canvas and previews"

    - <span id="preview-rendered-values"></span>[Preview rendered values](../features/shader-graph/workspace.md#preview-rendered-values)
    - <span id="navigate-the-graph"></span>[Navigate the graph](../features/shader-graph/workspace.md#navigate-the-graph)
    - <span id="find-a-node-in-the-graph"></span>[Find a node in the graph](../features/shader-graph/workspace.md#find-a-node-in-the-graph)
    - <span id="trace-a-connection"></span>[Trace a connection](../features/shader-graph/workspace.md#trace-a-connection)
    - <span id="inspect-a-value-along-a-wire"></span>[Inspect a value along a wire](../features/shader-graph/workspace.md#inspect-a-value-along-a-wire)
    - <span id="label-and-describe-a-node"></span>[Label and describe a node](../features/shader-graph/workspace.md#label-and-describe-a-node)
    - <span id="organize-the-canvas"></span>[Organize the canvas](../features/shader-graph/workspace.md#organize-the-canvas)

??? info "Stages and reusable functions"

    - <span id="edit-guarded-stages"></span>[Edit guarded stages](../features/shader-graph/stages.md#edit-guarded-stages)
    - <span id="inspect-varyings"></span>[Inspect varyings](../features/shader-graph/stages.md#inspect-varyings)
    - <span id="pass-a-vertex-value-to-the-pixel-shader"></span>[Pass a vertex value to the pixel shader](../features/shader-graph/stages.md#pass-a-vertex-value-to-the-pixel-shader)
    - <span id="extract-a-helper-with-multiple-results"></span>[Extract a helper with multiple results](../features/shader-graph/stages.md#extract-a-helper-with-multiple-results)

??? info "Nodes and presets"

    - <span id="start-from-a-preset-or-apply-one-to-a-sample"></span>[Start from a preset or apply one to a sample](../features/shader-graph/nodes.md#start-from-a-preset-or-apply-one-to-a-sample)
    - <span id="built-in-operations-and-extern-inputs"></span>[Built-in operations and extern inputs](../features/shader-graph/nodes.md#built-in-operations-and-extern-inputs)
    - <span id="uv-transforms"></span>[UV transforms](../features/shader-graph/nodes.md#uv-transforms)
    - <span id="pixel-effects"></span>[Pixel effects](../features/shader-graph/nodes.md#pixel-effects)
    - <span id="fake-3d-sprites"></span>[Fake 3D sprites](../features/shader-graph/nodes.md#fake-3d-sprites)
    - <span id="complex-numbers"></span>[Complex numbers](../features/shader-graph/nodes.md#complex-numbers)
    - <span id="quaternion-rotations"></span>[Quaternion rotations](../features/shader-graph/nodes.md#quaternion-rotations)
    - <span id="symmetry-and-tiling"></span>[Symmetry and tiling](../features/shader-graph/nodes.md#symmetry-and-tiling)
    - <span id="seeded-random-values"></span>[Seeded random values](../features/shader-graph/nodes.md#seeded-random-values)
    - <span id="noise-and-tiles"></span>[Noise and tiles](../features/shader-graph/nodes.md#noise-and-tiles)
    - <span id="pattern-masks"></span>[Pattern masks](../features/shader-graph/nodes.md#pattern-masks)
    - <span id="halftone-screens"></span>[Halftone screens](../features/shader-graph/nodes.md#halftone-screens)
    - <span id="pixel-perfect-masks"></span>[Pixel Perfect masks](../features/shader-graph/nodes.md#pixel-perfect-masks)
    - <span id="signed-distance-fields"></span>[Signed distance fields](../features/shader-graph/nodes.md#signed-distance-fields)
    - <span id="combining-distance-fields"></span>[Combining distance fields](../features/shader-graph/nodes.md#combining-distance-fields)
    - <span id="color-and-composite-nodes"></span>[Color and Composite nodes](../features/shader-graph/nodes.md#color-and-composite-nodes)
    - <span id="color-tiles-example"></span>[Color tiles example](../features/shader-graph/nodes.md#color-tiles-example)
    - <span id="eclipse-example"></span>[Eclipse example](../features/shader-graph/nodes.md#eclipse-example)
    - <span id="screen-print-example"></span>[Screen-print example](../features/shader-graph/nodes.md#screen-print-example)

<span id="edit-a-shader-in-shader-graph"></span>[Start with the Shader Graph walkthrough →](../features/shader-graph/index.md#edit-a-shader-in-shader-graph)
