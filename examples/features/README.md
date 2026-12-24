# features

Buildable feature tour for standard Luau and Tua's game and editor tools.
The project already sets `language = "luau"` in `tua.toml`. The WAV, OGG,
and font fixtures are intentionally metadata
placeholders, so replace those with playable assets before running the entire
tour in LÖVE. The headless modules can run without LÖVE after building.

```sh
tua check
tua build
```

From the repository root:

```sh
make check-example EXAMPLE=examples/features
make build-features
```

`coverage.json` maps every guide in the documentation's **Features** section to
a focused `.tua` file in this tour. Run `make feature-examples-check` from the
repository root to validate the map, file descriptions, and `src/main.tua`
imports. The check also runs in `make verify` and `make ci-check` so new feature
guides cannot silently omit an example.

## Files

- `src/fixed_step.tua` runs gameplay timers inside a fixed-rate tick and keeps a press
  from a frame with no tick. See the [fixed-step guide](../../docs/features/fixed-step.md) and
  `examples/framework/fixed-step`.

- `src/hex.tua` picks the hex cell under a point, stores cells by integer key,
  marks a range, checks a line of sight, converts to offset coordinates,
  finds a movement range and a route, aims and mirrors a shape, finds the
  cells in sight, keys a river edge and lists the cells on screen. See the
  [Hex grids guide](../../docs/features/hex-grids.md) and the playable
  `examples/games/hex-scout`.

- `src/grid.tua` finds an eight-way movement range and route on a square map
  with walls and rubble, collects the route, compares four-way movement and
  keys a wall between two cells.
  `src/priority_queue.tua` orders unit turns by time with `PriorityQueue`.
  See the [Square grids guide](../../docs/features/square-grids.md), the
  [Priority queues guide](../../docs/features/data-structures/priority-queues.md) and the playable
  `examples/games/grid-tactics`.

- `src/collision.tua` demonstrates swept movement, a rideable one-way lift, ECS owner removal and
  native physics registration. See [Collision and physics](../../docs/features/collision/index.md)
  and the playable [collision](../framework/collision) and [physics](../framework/physics) workshops.

- `src/resources.tua` demonstrates typed directory members held by a cleanup scope.
  See the [Resources guide](../../docs/features/resources.md) and playable `examples/framework/resources`.

- `src/layout.tua` centers a [pause panel](../../docs/features/layout.md), tests its
  bounds after resizing and inspects an overflowing toolbar. Try the
  [layout playground](../framework/layout-playground) to see the constraints live.
- `src/motion.tua` uses [Motion and IK](../../docs/features/motion/index.md)
  to guide a limb and a loose cord. Try the [Soundings workshop](../framework/motion).
- `src/timers.tua` shows recurring callbacks, cancelable handles, duration
  progress, a sequence written as one function and independent timing. See the [Timers guide](../../docs/features/timers.md)
  and `examples/framework/timers` for the playable LÖVE example.

- `src/screens.tua` demonstrates an independent scene stack, typed destination
  arguments, a pause overlay and visit-owned cleanup. Run `examples/framework/screens`
  for the playable native LÖVE example.

- `src/cleanup_scope.tua` registers a signal handler and a store watcher in a
  cleanup scope, ends a child scope early, spawns an ECS entity with rollback
  and groups markers under a single batch lifetime.
  Try the [prefab workshop](../framework/prefabs) for a full level.

- `src/level_authoring.tua` samples a world-space corner from a generated level.
  The level importer reads the small PGM height map and manifest under `maps/`.
  See the [Level Authoring guide](../../docs/features/levels/index.md).

- `src/dialogue.tua` constructs a typed, renderer-independent dialogue player and
  demonstrates bounded history, accepted replies, owned snapshots and redaction.
  The separate `examples/dialogue` project demonstrates authored `.tdialogue`
  files; see the [dialogue guide](../../docs/features/dialogue/index.md) for the complete workflow.

- `src/logging.tua` shows opt-in `Log` levels, scoped messages, buffered file
  output, and a bounded screen overlay. In the Game Console, filter by level or
  scope and click a message's source location to open its `.tua` call site.

- `src/localization.tua` and `src/locales/{en,fr}.lua` demonstrate the opt-in
  `I18n` helper, literal key assistance, named arguments, plurals, and a player
  locale selected explicitly at runtime.

- `src/types.tua` covers primitive types, `any`, aliases, table shapes,
  optional fields, unions, literal string unions, and
  annotated locals.
- `src/functions.tua` covers annotated function parameters and returns, explicit nil defaults
  and optional parameters, inferred return hovers, call checking, and
  table-field mutation.
- `src/compound.tua` covers `+=`, `-=`, `*=`, `/=`, and `%=` lowering for
  locals, field chains, and indexed targets with single-evaluation receiver/index behavior.
- `src/inference.tua` covers local type inlay hints, inferred function return
  hovers, parameter-name hints, field-chain inference from annotated locals,
  native function type aliases and fields with named parameters and typed
  varargs,
  stable inferred-local reassignment contracts, explicit optional
  initialization, array/index inference, numeric and generic loop variable
  inference, optional typed `table.remove` results, and the permissive `any` boundary.
- `src/modules.tua` covers normal Lua `require(...)` usage, plain Lua module
  interop, and cross-file go to definition for required module exports.
- `src/imports.tua` covers standard `require(...)` module bindings that resolve
  child-relative and project-module paths and emit canonical plain Lua requires.
- `src/require_graph.tua` covers snapshot-indexed require edges and export
  lookup for Luau and plain Lua modules.
- `src/scopes.tua` covers lexical scope maps, shadowed locals, and module
  aliases as scoped symbols.
- `src/project_types.tua` covers the project-aware type database: aliases
  resolved through `require` aliases and LuaDoc-provided types from `.lua`
  files, including LuaDoc overload and typed-vararg examples.
- `src/classes.tua` covers ordinary Lua prototype tables and metatables,
  structural instance data, shared methods, and explicit typed construction.
- `src/protocols.tua` covers structural function contracts, heterogeneous
  arrays, and checked dispatch. Its assertions can run with Lua without LÖVE.
- `src/generics.tua` covers generic aliases, inferred generic function calls,
  and generic factory inference with concrete member types.
- `src/polymorphism.tua` and `src/polymorphism/actors.tua` demonstrate imported
  instance types, base-typed collections, virtual dispatch, and explicit typed
  adapters for unrelated objects. After building, run their assertions without
  LOVE using `cd build && lua -e 'require("polymorphism")'`.
- `src/lua_cheatsheet.tua` is an extensive Lua-in-Tua cheatsheet based on the
  referenced Lua cheatsheet. It covers comments, primitives, tables, operators,
  shorthand function calls, lookups, control flow, functions, closures,
  varargs, modules, metatables, prototype inheritance, portable explicit iterators,
  runtime tag checks, OOP-style methods, typed receivers, error
  handling, standard libraries, coroutines, environments, debug/GC APIs, LuaJIT
  boundaries, and LÖVE helper surfaces, with comments describing how Tua should
  interpret each feature.
- `src/formatting_lints.tua` demonstrates the clean baseline enforced by the
  default `formatting_lints` diagnostic profile.
- `src/luacats_emit.tua` demonstrates the optional LuaCATS emission mode for
  aliases, annotated locals, function signatures, and stable module exports.
- `src/luals_provider.lua` and `src/luals_annotations.tua` demonstrate the
  expanded LuaLS/LuaCATS annotation subset: literal unions, optional shorthand,
  arrays, LuaCATS tuples, dictionaries, function types, shallow metadata tags, and
  resolved deprecation metadata.
- `src/comments.tua` demonstrates documentation comments on a function and a
  prototype method, including parameter and return descriptions for editor hover.
- `src/inline_ignores.tua` and `src/inline_ignores_file.tua` demonstrate
  default exact-code suppression on the same line, next line, or an entire
  file from its first nonblank line.
- `src/luahelper_lints.tua` demonstrates opt-in LuaHelper parity diagnostics
  for assignment/local declaration arity, unused assignments, and local
  functions that are referenced but never directly called. Its commented
  primitive-operator example explains the upstream TL1100 type error.
- `src/luajit.tua` demonstrates stable inferred locals alongside opt-in
  LuaJIT guidance for table-shape drift, hot-loop dynamic writes, and the
  `any` escape hatch. The feature is disabled by default, so the example
  remains buildable without warnings.
- `src/ecs.tua` demonstrates Tua's zero-setup ECS and inferred nullable lookup wrappers: component schemas, typed
  component readers for repeated indexed access,
  world/entity/query/system APIs, component diagnostics, and a system update
  over matching position and velocity data. Builds include `tuaecs.lua` only
  because the source uses the built-in `ECS` module.
- `src/object_pool.tua` demonstrates zero-setup object pooling with a typed
  factory, prewarming, reset-on-release behavior, duplicate-release safety,
  item-aware editor support, and on-demand `tuaobjectpool.lua` emission.
- `src/behavior_tree.tua` demonstrates selectors, sequences, conditions,
  actions, waits, independent runners, and the source-linked static VS Code
  preview. Open it and run **Tua: Preview Behavior Tree**.
- `src/behavior_tree_ecs.tua` shares one tree across ECS enemies with typed actor/runner aliases, keeps a
  runner per enemy, and reuses short-lived effect payloads through a prewarmed
  object pool. Its headless update loop also shows cancellation and release.
- `src/camera.tua` demonstrates the opt-in built-in camera, following a target,
  updating, and drawing world content through the camera.
- `src/tweening.tua` demonstrates the opt-in tween module, easing, delay, and
  per-frame updates.
- `src/audio.tua` demonstrates a typed audio system with static bus and cue
  names. Its placeholder WAV supports checking; use `examples/love/audio-system` to
  play audio and inspect analysis metadata.
- `src/audio_design.tua` renders a short, seeded SoundData cue with the opt-in
  `AudioDesign` global and gives the result a `Source` type.
- `src/roguelike.tua` demonstrates seeded `Rot` generation, pathfinding,
  visibility, dice, and colors without a LOVE dependency.
- `src/lua_doc_types.lua` is a plain Lua type provider used by
  `src/project_types.tua`; it demonstrates `---@class`, `---@field`,
  literal-union aliases, `---@overload`, `---@vararg`, and the LuaHelper
  `identifier` keyword.
- `src/navigation.tua` is a compact same-file sample for go to definition,
  references, rename, document symbols, inlay hints, and semantic highlighting.
- `src/assets.tua` covers typed LÖVE asset loader helpers such as
  `image "assets/player.png"`, `sound "assets/jump.wav"`,
  `music "assets/theme.ogg"`, `font("assets/ui.ttf", 18)`, `shader`,
  `imageData`, `canvas`, `quad`, `spriteBatch`, and `particles`, plus LOVE
  object method completion/signature behavior such as preferring
  `player:setFilter()` over `player.setFilter()`. Hover asset strings to see
  metadata, and edit inside the strings to try helper-specific asset-path
  completion. `ShaderScan.safe_send` demonstrates optional shader uniforms.
  LOVE code actions can also rewrite obvious raw constructors into helper calls.
- `src/shaders.tua` demonstrates `ShaderScan.new()`, loading a shader by its
  project-root-relative path, restoring uniforms before a compiled replacement
  becomes active, polling for edits, and reading the live shader binding during
  drawing. `src/assets.tua` covers uniform checking and the
  `shader` asset helper.
- `src/shader_preload.tua` demonstrates a loading screen that processes one
  shader per update, displays counts and individual errors, allows retry or
  cancellation, then draws with shaders from the same `scanner.s` collection.
- `src/game_math.tua` covers the opt-in `math` and `love.math` game helpers:
  `tau`, `clamp`, `lerp`, `inverseLerp`, `remap`, `sign`, `round`,
  `smoothstep`, `damp`, `rgb`, `rgba`, `hsvToRgb`, and `rgbToHsv`, including
  byte-to-LOVE color tables, frame-rate-independent damping, HSV conversion
  and per-file emission only for referenced helpers.
- `src/vectors.tua` covers the built-in LOVE-friendly `Vec2` type, the
  `vec2(x, y)` constructor, `x`/`y` field completion and hover, conservative
  BrineVector properties/operators, and bundled BrineVector Lua emission.
- `src/sprites.tua` covers the experimental built-in `spriteSheet({...})`
  helper: image validation, grid geometry, registration origins, ordered
  multi-row ranges, exact animation and marker names, per-animation frame
  overrides, FPS or anim8 duration tables, `onLoop` callbacks/methods,
  `SpritePlayer` playback/manual seeking, nested configuration completion, and
  bundled `anim8.lua` plus `tuasprite.lua` build output.
- `src/signals.tua` covers the built-in `signal()` helper: inferred
  `SignalBus` locals, method completion/hover/signature help for event
  registration and emission, known event-name string completion, typed
  payload schemas inferred from listener callbacks or `declare(...)`,
  payload-checked `emit(...)` calls, and bundled `tuasignal.lua` build output.
- `src/state_machine.tua` covers the built-in `stateMachine({...})` helper:
  statically derived state and event unions, event methods, callback names,
  state/event string suggestions, hover and signature help, and on-demand
  `tuastatemachine.lua` build output.
- `src/input.tua` covers the built-in Baton-backed `input({...})` helper:
  LOVE key, scancode, mouse, gamepad-axis, button, and hat sources; statically
  derived control and pair names; name-aware scalar or x/y return signatures;
  active-device typing; and on-demand `baton.lua` build output.
- `src/store.tua` covers the explicit `store({...})` helper: inferred state
  fields, typed reads and updates, whole-store subscriptions, keyed watcher
  signatures, idempotent unsubscribe functions, and on-demand `tuastore.lua`
  build output. Go to Definition on a field read from `store:get()` opens its
  initial state key.
- `src/save_contracts.tua` defines a typed save schema and a named migration function;
  the optional `tuasave.lua` runtime is included only when this module is used.
- `src/assets/` contains placeholder files used by static asset validation,
  asset-path completion, and asset metadata hovers.
- `src/main.tua` ties the feature modules together while keeping ordinary
  `require` calls unchanged and lowering static `import` calls to Lua
  `require`.
- `src/legacy.lua` is intentionally plain Lua. Builds copy it unchanged into
  `build/`, while the LSP can still infer simple returned module exports from
  it.

Workflow features have their own runnable projects: `examples/tooling/unit-testing`
for Busted, `examples/love/audio-system` for audio analysis, `examples/tooling/linter` for
diagnostics, `examples/love/love-minimal` for build/run and hot reload, and
`examples/games/starfall` for a complete game. Shader and asset editor behavior is
in `src/assets.tua` with `src/assets/wave.glsl`; the source-mapping and
navigation samples are in `src/navigation.tua`.

Open `src/assets/stage-link.glsl` in Shader Graph. Drag the green `vec2`
output of `gradient` in Vertex to the `uv` input of `band` in Pixel. Review
the varying and both uses. Apply the edit, then undo once to restore the file.

The `assets/wave.glsl` sample is a compilable LÖVE pixel shader. With LÖVE
installed, `tua check` validates it; see `[shaders]` in the configuration reference
for desktop/GLES targets and disabling external compilation.

The asset example includes a literal inline LÖVE shader. Its `tint` uniform
supports completion, hover, definition, and value checking; `tua check` also
compiles it when a shader validator is available.

Run the animated wave on the player image from this directory with
`tua build` followed by `love build --wave`. The flag starts the ShaderScan
example on its own. Save edits to `src/assets/wave.glsl` and rebuild while
the demo runs to watch the texture ripple change. Try changing `0.01` to
`0.04` for a stronger wave.

Run `tua build` and `love build --astronaut` for the graph-authored version
of the reflection below. Open `src/assets/astronaut.glsl` in Shader Graph.
Press **Cmd/Ctrl+F** and search for `Wave`. Step through the two matches
with Enter, then press Escape to return. Search for `p` and click the result.
In **Inspector → Node details**, enter `Sprite offset` as the display label
and `Center the astronaut before cropping` as the description. Save details,
then click the speech bubble to see the note. The GLSL still uses `p`.
Follow the subtraction named `p` into **Length** and the **X** and **Y**
wires into the sprite crop. In **GLSL variable**, rename `p` to `relativeUV`.
Check the reads in the open shader, then undo to restore the declaration and
every read. The **Sprite offset** label stays on the card.

Run `tua build` and `love build --presets` to see two Wave instances share
a helper. Open `src/assets/preset-layers.glsl` in Shader Graph. Change the
second **strength** from 0.006 to 0.018 and rebuild. Only the reflection
changes. **Reset instance** restores the selected call's recipe defaults.
Use Undo to recover the example's custom settings.

Run `tua build` and `love build --eclipse` for a solar eclipse and orbiting
satellite. Open `src/assets/eclipse.glsl` in Shader Graph. Change the moon's
**SDF Circle → Radius** from 0.268 to 0.18, save and rebuild to turn the
crescent into a ring.

Run `tua build` and `love build --print` for a moving screen-print sunset.
Open `src/assets/screen-print.glsl` in Shader Graph. Try **Halftone Color →
Scale** at 0.75 and 1.5. Save and rebuild to compare dot spacing. Follow
**Ripple → Sine Waves** to change the motion of the sea.

Run `tua build` and `love build --tiles` to see four rows of rotated sprites.
Open `src/assets/color-tiles.glsl` in Shader Graph and follow **Cell Index**
to **Random Color**. Try changing **Angle Deg** from 15 to 45, then save
and rebuild to rotate the sprites without changing their backgrounds.

Run `tua build` and `love build --billboard` to project the player sprite.
Open `src/assets/billboard.glsl` in Shader Graph and follow the Mask wire
from **Billboard UV** to **Sprite Texture Sample**. Try changing **Rotate
UV → Angle** from 0.12 to 0.6, then save and rebuild for ShaderScan.

Run `tua build` and `love build --sheet` to swirl one animated frame of a
sprite sheet. Open `src/assets/sprite-sheet.glsl` in Shader Graph and follow
**Sprite UV** to **Twirl UV** and **Sheet UV**. Try changing the `2.5` before
**Sine**, then save and rebuild. `draw_sheet` in
[shaders.tua](src/shaders.tua) sends the frame's quad.

Run `tua build` and `love build --bloom` to see lights that glow. Hold
**Space** to compare with the picture before the glow. Open
`src/assets/bloom.glsl` in Shader Graph and change **Strength** on the
**Bloom** card, then save and rebuild. `draw_bloom` in
[shaders.tua](src/shaders.tua) has the Canvas code.

Run `tua build` and `love build --colors` for a masked hue shift. Open
[color-layers.glsl](src/assets/color-layers.glsl) from the second shader
path in [shaders.tua](src/shaders.tua). Change **Hue Shift → Shift** from
`0.33333333` to `0.0`, or set **Effect Mix → Opacity** to `0.0`. Both edits
restore the original image. Save and rebuild to reload the game shader.

Follow the [Shader Graph guide](https://kyonru.github.io/tua-lang/features/shader-graph/) for a first edit.
To try Shader Graph, run **Tua: Open Shader Graph** on the shader path in
[shaders.tua](src/shaders.tua) and edit the wave multiplier directly on its
number card. Drag the `20.0` output to the multiplier's **B** input to see how
a shared constant appears in GLSL. Undo to restore independent values.
With shader validation enabled, change `Texel` to `invalidPixel` in the text
editor. Select the marked call to inspect the stage, use **Copy raw errors**,
then undo. The marker clears without saving.
Press **Shift+A** and drag `screen_coords` from **Shader Parameters**
onto **Texel → UV** to replace just the `uv` argument. Undo once. Drop
`screen_coords` on empty canvas to reveal **X**, **Y** and **vec2**.
Search `extern` and drag `time` onto empty canvas to move its connected
card without changing the shader.
The **Extern** card for `time` supplies the wave calculation. Try selecting
`0.01` and adding **Cosine** from the palette to edit its **Angle** input
in place. Undo before continuing.
Drag **Sine** onto empty canvas, set **Angle** to `0.5` and wire the result
to **B** on the Multiply card that uses `0.01`. Press **P** on the new Sine
card to pin a Code Preview showing `sin(0.5)`. Edit the angle in text and
watch the snippet update. Undo both edits before continuing.
Select `0.01`, press **Shift+A**, and add **Multiply**. Select that Multiply
card and choose **Create subgraph** in the palette. Name it `tuaGain`, change
its factor, then return to **All GLSL** and drag `tuaGain` onto `20.0`.

Try [shader_controls.tua](src/shader_controls.tua) for a two-image draw.
Open [controls.glsl](src/assets/controls.glsl) from the shader path. In
**Inspector → Controls**, search for `offset vec2` and press Tab to move
from X to Y. Search for `gain`, choose **Show 2 uses** and open each
highlighted occurrence on the same line. Clear the search and expose
`gain` as `amount`.
Send `shader:send("amount", 0.125)` before drawing if you keep the change.
Edit offset X and tint alpha, then demote `amount` to `0.125` and remove its
send. The example uses `player.png` as its sprite and `detail.png` for
`noiseMap`. Choose these in Controls to see the corresponding game calls.

Open [selection.glsl](src/assets/selection.glsl) and copy Sine and Cosine
from `helper` into `effect`. Connect `time` to Sine and replace the wave
amplitude `0.01` with Cosine. Undo restores the original wave. The same
`time` uniform works with the wave example.

Open [love-inputs.glsl](src/assets/love-inputs.glsl) to trace the **Size**
output of **Screen Size** to Divide. Load the file with
`love.graphics.newShader("assets/love-inputs.glsl")` and draw a white rectangle
with that shader. The gradient follows the current render target's size.
LÖVE supplies the dimensions automatically.

Open [stage-link.glsl](src/assets/stage-link.glsl) for a two-stage gradient.
Choose **Controls → Varyings → Pass value…** and pass `gradient` to
`band = uv`. Preview and apply, then draw a mesh with this shader to see
the red and green channels change at different rates. It needs no uniforms.

Open [typed-wires.glsl](src/assets/typed-wires.glsl) to try independent X and Y
outputs. Click **Y**, choose **Connect · Vector 2** with the **X** input and
undo. Choose **position** under **Subgraphs** to see the matrix and position
inputs. Load this shader in place of `assets/wave.glsl` in the same example.
It needs no uniforms.

To layer a preset on top of the wave, select **Texel** and choose
**Presets → Posterize → Apply to Texel**. Change **levels** on the new
card and undo both edits. For a standalone preset, open
[wave-preset.glsl](src/assets/wave-preset.glsl), choose **effect** from
**Subgraphs**, and adjust **strength**. The example already sends `time`,
so you can also load this file from [shaders.tua](src/shaders.tua).

For a finished version, open [wave-subgraph.glsl](src/assets/wave-subgraph.glsl)
with Shader Graph. Choose **Open ↗** on either `tuaGain` call and edit `0.75`.
To run it in the same ShaderScan example, change the asset path in
[shaders.tua](src/shaders.tua) to `assets/wave-subgraph.glsl`. Rebuild and restart with `love build --wave`.
Compare `0.75` with `0.25` to see both the spacing and strength change.

For two results, load [subgraphs.glsl](src/assets/subgraphs.glsl) in the
same example. Click `signalA(x)`, Shift-click `cos(y)` and choose **… →
Extract selection**. Name the helper `waves` and preview its return and
`out` parameter. Apply, select the call and choose **Add linked instance**.
Wire the new return to the blue channel of the final `vec4`. Use **Detach
instance** on that second call, open its private helper and change the gain.
The two calculations still share the `time` extern.

Select **uv** in [subgraphs.glsl](src/assets/subgraphs.glsl). Use `[` and `]`
to follow X into `signalA` and Y into **Cosine**. On the Y path, press **F**
to frame that branch, then **Shift+F** to restore your view. Press **Escape**
to see both paths. Drop **Code Preview** on the wire into **Cosine** and
click **Frame branch** on the preview. Check that the preview still shows
`uv.y` and the shader text is unchanged.

To build a branch in the original [subgraphs.glsl](src/assets/subgraphs.glsl),
drag **uv → X** onto empty canvas, type `sine` and press **Enter**. Wire
the new draft into **Cosine → Angle** to get `cos(sin(uv.x))`. Undo once
to restore `cos(y)`.

Drag **Sine** from the palette over the wire into **Cosine**. Check for
**Insert Sine → Cosine · Angle** and drop it to get `cos(sin(y))`. Drag
that **Sine** card over the wire into `signalA` and hold **Alt** (**Option**
on macOS) until you release. **Move only** keeps `cos(sin(y))` and
`signalA(x)` unchanged.

[Layout](src/layout.tua) also compares editing a single axis with replacing both constraints on a toolbar.
