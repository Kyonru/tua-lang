---
icon: lucide/eye
---

# Shader Graph preview plan

**Implemented.** This plan decides the deferred W39 (local node probes), W40
(preview settings) and `Preview` rows of the
[authoring inventory](https://github.com/Kyonru/tua-lang/blob/main/editors/vscode/test/shader-graph-inventory.csv).
W41 (paired game preview) and W42 (apply to a target) stay deferred.

Start with one interaction on `examples/features/src/assets/wave.glsl`. Turn on
the preview of the **Sine** card. Its thumbnail shows the grayscale wave that
`sin(uv.y * 20.0 + time)` produces over a square. Select **Pixel Color**, open
the **Preview** tab in the side panel and choose the **Star** sprite. The star
shows the finished wave distortion. Press play beside `time`: both previews
animate, while the GLSL, the undo history and the saved file stay unchanged.
Drag the `0.01` amplitude field and watch the distortion change before you
release it. Releasing writes the value to GLSL exactly as today.

## Next steps

M14A–M14G cover the probe, the renderer and the Preview tab. A trial with 304
shaders from public LÖVE projects then showed what to fix before qualifying the
feature. M14I–M14N hold those fixes. After them, all 255 shaders that LÖVE
compiles draw, up from 143, and 244 match LÖVE, up from 134. M14H has one open
check. The [directives plan](directives.md) then made connections
editable beside `#define` and `#ifdef`, in 91 of the 104 shaders where they were
read-only. The order was:

1. [M14I · Useful first picture](#m14i-useful-first-picture). Most shaders that
   draw correctly look blank with the default scene.
2. [M14J · Wrong or stale results](#m14j-wrong-or-stale-results). These are
   bugs that mislead.
3. [M14K · Desktop LÖVE GLSL](#m14k-desktop-love-glsl). A third of the
   shaders LÖVE accepts do not compile in the preview.
4. [M14L · More shader forms](#m14l-more-shader-forms).
5. [M14M · Findings from the second run](#m14m-findings-from-the-second-run).
6. [M14N · The last 11 shaders](#m14n-the-last-11-shaders-that-differ-from-love).
7. [M14H · Qualify](#m14h-qualify), measured again after these changes.

See [What real LÖVE shaders showed](#what-real-love-shaders-showed) for the
numbers behind this order.

## How other editors build previews

The four editors share one idea: compile a variant of the shader that stops at
the previewed value and paints it, using stand-in values for anything the
engine normally supplies. They differ in where the preview lives, how much
they batch, and how they treat runtime inputs.

### Godot VisualShader

- **Probe generation.** `ShaderGraph::generate_preview_shader` in
  [`modules/visual_shader/shader_graph.cpp`](https://github.com/godotengine/godot/blob/master/modules/visual_shader/shader_graph.cpp)
  always emits a 2D `shader_type canvas_item` shader, whatever the real shader
  mode is. It writes only the upstream nodes of the previewed node, then
  paints one output port. Scalars become gray, integers and booleans are
  converted to float, `vec2` fills red and green, `vec3` fills RGB and `vec4`
  writes the whole color. Transform ports are refused.
- **Stand-in inputs.** In preview mode, input nodes use a fixed table
  (`VisualShaderNodeInput::preview_ports` in
  [`visual_shader.cpp`](https://github.com/godotengine/godot/blob/master/modules/visual_shader/visual_shader.cpp)):
  `NORMAL` becomes `vec3(0, 0, 1)`, `COLOR` becomes `vec4(1.0)`,
  `viewport_size` becomes `vec2(1.0)`, and `TIME` and `UV` stay live. Unlisted
  inputs and every varying read become zero.
- **Per-port toggle.** Each node stores
  [`output_port_for_preview`](https://docs.godotengine.org/en/stable/classes/class_visualshadernode.html)
  (−1 for none). The editor's port preview widget recompiles on a deferred
  "graph changed" signal. It draws a checkerboard only for `vec4` ports, where
  alpha matters. Its size is an editor setting (`port_preview_size`).
- **Preview parameters.** Uniform values used by previews are stored on the
  shader as preview-only parameters, separate from defaults, and changes are
  undoable. The **Copy/Paste Parameters** commands exchange them with a real
  material in the scene. Previews are disabled for nodes that depend on
  per-instance parameters.
- **Main preview.** A
  [material preview pane](https://docs.godotengine.org/en/stable/tutorials/shaders/visual_shaders.html)
  is toggled from the toolbar, next to a button that shows the generated code.

### Blender

- **Batched renders.** Shader node previews
  ([`node_shader_preview.cc`](https://github.com/blender/blender/blob/main/source/blender/editors/space_node/node_shader_preview.cc))
  render one preview scene per node tree. All value-type node previews are
  rendered together in a single pass, each written to its own Arbitrary
  Output Variable (AOV). Only nodes that output a full shader get their own
  render, with the node routed to the material output.
- **Invalidation.** A refresh counter on the node tree invalidates previews.
  A background job restarts when the tree changes during a render.
  Resolution is a user preference, and the preview world is a flat dark gray.
- **Socket choice.** A node previews its main output socket. Output nodes
  preview their main input, and an unlinked input is previewed only when it
  holds a plain value.
- **Placement.** Blender 4.0 moved compositor node previews into an
  [overlay drawn above each node](https://wiki.blender.org/release_notes/4.0/vfx/)
  with one toggle for all previews, so previews never change node layout.
  Shader-editor thumbnails are also offered by add-ons such as
  [Node Peek](https://extensions.blender.org/add-ons/node-peek/).
- **Viewer gesture.** [Node Wrangler](https://docs.blender.org/manual/en/4.4/addons/node/node_wrangler.html)
  connects the clicked node's output to the final output with
  Shift-Ctrl-click, so any node can be inspected in the main viewport.

### Unity Shader Graph

- **Node previews.** Most nodes show "the main output value at that stage in
  the graph" ([Node](https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Node.html)).
  Previews collapse per node or all at once from the context menu.
- **Preview mode.** [Preview Mode Control](https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Preview-Mode-Control.html)
  picks 2D or 3D. **Inherit** decides from the node type, the Sub Graph
  setting and upstream nodes. Sub Graphs carry their own mode.
- **Main Preview.** The [Main Preview](https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Main-Preview.html)
  renders the whole shader on a primitive or custom mesh, updates in real
  time, and can be dragged to any corner. A separate
  [Preview node](https://docs.unity.cn/Packages/com.unity.shadergraph@7.4/manual/Preview-Node.html)
  gives a large preview at one point when node previews are collapsed.
- **Preview-safe code.** Previews cannot reach the render pipeline libraries,
  so custom code must branch on
  [`SHADERGRAPH_PREVIEW`](https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Custom-Function-Node.html)
  and supply default values for the preview.

### Unreal Material Editor

- **Viewport and node preview.** The
  [viewport](https://dev.epicgames.com/documentation/en-us/unreal-engine/previewing-and-applying-your-materials-in-unreal-engine)
  shows the material on built-in or custom meshes under adjustable preview
  scene lighting. **Start Previewing Node** routes one node to the viewport
  and colors it blue. Only one node is previewed at a time.
- **Update controls.** The
  [toolbar](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-material-editor-ui)
  has a **Live Update** menu that controls which previews update in real time,
  and Spacebar forces node previews to refresh. **Preview State** previews
  the graph for a chosen feature level, quality or static switch value.
  **Hide unrelated nodes** isolates the selected branch.
- **Cost.** The **Stats** panel reports instruction counts and compiler
  errors. Platform stats compile for several targets.
- **Tuning without recompiling.** Material Instances change scalar and vector
  parameters without recompiling. Constants do not, so the docs recommend
  exposing tunable values as parameters.

## What this means for LÖVE

LÖVE is unusually well suited to an editor preview. Its shaders are short
GLSL bodies that LÖVE wraps with a fixed preamble before compiling.

### Use LÖVE's own preamble

LÖVE 11.5's
[`wrap_GraphicsShader.lua`](https://github.com/love2d/love/blob/11.5/src/modules/graphics/wrap_GraphicsShader.lua)
compiles a `glsl1` shader as `#version 100` on GLES, which is exactly the
dialect WebGL 1 accepts. It compiles a `#pragma language glsl3` shader as
`#version 300 es`, which WebGL 2 accepts. Tua already ships these preambles,
adapted only in their line markers, in
`crates/tua-core/src/shader_validation/generated/love-11.5.json`.
`shader_compile_units(source, Gles)` already produces the exact pixel and
vertex units LÖVE compiles on mobile, with the zlib notice preserved.

The preview therefore compiles the same text LÖVE would. It adds no Tua header
and no second definition of `Texel`, `extern`, `number`, `MainTex`,
`VaryingTexCoord`, `love_PixelCoord` or the gamma helpers.

### Map each runtime value to a preview control

| In a LÖVE game | Shader input | Preview stand-in |
| --- | --- | --- |
| `love.graphics.draw(image)` | `MainTex`, `VaryingTexCoord` 0–1 | The preview sprite |
| `love.graphics.draw(image, quad)` | `VaryingTexCoord` covers the quad | Optional **Quad region** for sprite sheets |
| `love.graphics.setColor` | `ConstantColor`, clamped to 0–1 | **Tint** |
| Mesh vertex colors | `VertexColor` | White for sprites |
| Window or Canvas size | `love_ScreenSize.xy` | Preview size in pixels |
| Drawing to the screen or a Canvas | `love_ScreenSize.zw`: (−1, height) on screen, (1, 0) on a Canvas | **Target: Screen / Canvas**. Only `love_PixelCoord` changes. |
| `translate`, `scale`, `rotate` | `TransformMatrix` | Identity, then fit to the preview |
| Orthographic projection | `ProjectionMatrix` | Orthographic for the preview size |
| `shader:send(name, value)` | `extern` and `uniform` values | Manual test sets |
| `t.gammacorrect` in `conf.lua` | `LOVE_GAMMA_CORRECT` | **Gamma correct** toggle, read from `conf.lua` when it is a literal |
| `love.graphics.setBlendMode` | Fixed-function blending | **Blend**: alpha, add, subtract, multiply, lighten, darken, screen, replace |
| `setDefaultFilter`, `Image:setFilter` | Texture sampling | **Filter**: linear or nearest, for pixel art |
| `Image:setWrap` | Texture wrapping | **Wrap**: clamp, repeat, mirrored repeat |

The values are confirmed in LÖVE 11.5:

- `Graphics::setColor` clamps the color and passes it to `setConstantColor`.
- The vertex stage computes `VaryingColor = gammaCorrectColor(VertexColor) * ConstantColor`.
- `Shader::updateScreenParams` sets the `love_ScreenSize.zw` flip for screen and Canvas targets.

### Dialect and precision

- **Language.** `glsl1` shaders use WebGL 1 or WebGL 2. `glsl3` shaders need
  WebGL 2 and show "Needs WebGL 2" otherwise.
- **Extensions.** Request `OES_standard_derivatives` before compiling,
  because LÖVE's preamble enables it when present. `ArrayImage`,
  `VolumeImage` and the multi-canvas `love_Canvases` form are refused until
  the fidelity gate covers them.
- **Precision.** LÖVE's GLES preamble declares `mediump` floats, and desktop
  WebGL usually computes them as `highp`. Desktop LÖVE is therefore the
  reference. An optional **Mobile precision** mode forces
  `precision mediump` through `GL_FRAGMENT_PRECISION_HIGH` handling and
  labels itself as an approximation.
- **Default vertex stage.** A pixel-only shader is paired with LÖVE's default
  `position()`, which returns `clipSpaceFromLocal * localPosition`, wrapped
  in the GLES vertex preamble.

### What real LÖVE shaders showed

On 2026-12-19, 304 distinct shaders from public LÖVE projects ran through the
core, stock LÖVE 11.5, the preview renderer and a VS Code host. LÖVE compiles 255
of them. The shaders stay in a local, Git-ignored test set.

| Result for those 255 | Shaders |
| --- | --- |
| Pixel Color draws | 143 |
| The preview's GLES program does not compile | 84 |
| `void effect()` | 12 |
| `effect()` takes `sampler2D`, so it is not recognized | 9 |
| Only `position()` | 7 |

- **Accuracy is good.** 134 of the 143 match LÖVE with inputs at zero and with
  sample values. All 304 open without a crash, and 104 use directives besides
  stage guards.
- **The default scene hides the result.** LÖVE would draw the same blank image,
  but it tells the author nothing:

  | Sprite | Inputs | Shaders of 143 that draw more than one color |
  | --- | --- | --- |
  | White square | Zero (today) | 12 |
  | White square | Sample values | 31 |
  | Colorful picture | Zero | 100 |
  | Colorful picture | Sample values | 131 |

- **Desktop GLSL is looser than GLES.** Of the 84, 47 use whole numbers where
  GLES needs decimals (the only problem in 31), and 18 give an extern a default
  value (the only problem in 11). The rest use loops with a runtime limit,
  array initializers, changing array indexes or a `1.0f` suffix. Compiling as
  GLSL ES 3.00 without other changes fixes only 7.

## Decisions

1. **Render with WebGL in the webview, not love.js.** Compile LÖVE's own GLES
   units. Stock desktop LÖVE remains the reference, and a fidelity gate keeps
   the preview honest. The preview is a design aid, not a validator.
2. **The core writes the preview programs.** `tua-core` owns projection,
   chains, byte ranges and emitted GLSL, so it writes the instrumented source
   ([architecture](../../project/architecture.md)). The webview never assembles GLSL from
   card labels.
3. **One program serves every preview of a function.** As in Blender, which
   renders all value previews in one pass, the core emits a single
   instrumented `effect` for each document version. A `tua_probe` uniform
   selects which value to paint. Thumbnails differ only in a uniform, so a
   document compiles one or two programs instead of one per card.
4. **Previews float above cards.** As in Blender's overlay, thumbnails are
   drawn above a card and do not change its size, wires or arrangement (G05).
   Previews are opt-in per card (Godot, Unity), with **Show all** and
   **Hide all**. **Pixel Color** is on by default.
5. **One main preview, inside the side panel.** A **Preview** tab joins
   **Inspector** and **Controls**. It follows the selection or a pinned card,
   like Unity's Main Preview and Unreal's **Start Previewing Node**.
   Ctrl/Cmd-click on a card pins it (Node Wrangler), and repeating the
   gesture cycles through its outputs. The palette's deferred `Preview` entry
   pins the chosen card, which covers the reference pass-through node without
   adding GLSL.
6. **The preview scene is a sprite.** Choose **Square**, **Circle**, **Star**,
   **Rounded square** or **Custom asset**, plus the LÖVE draw state from the
   table above. As in Unity's Inherit mode, each card picks a scene
   automatically: a sprite for color values, the drawn texture for `Image`
   values, and a grid mesh for `position()` values. Any card can override it.
7. **Runtime values come from manual test sets.** The preview never connects
   to a game. Inputs that the game sends are listed with editable values.
   Named sets are saved in the optional `.tuashader` layout file. As in
   Godot, test-set values are separate from shader defaults. Copy a set as
   Lua `shader:send` calls, or seed one read-only from literal `shader:send`
   calls that Tua already finds in project code.
8. **Tune without recompiling.** As with Unreal's Material Instances, the
   core turns editable literals into preview uniforms (`tua_k12`). Dragging
   a number field updates every preview at once, and the GLSL edit happens
   only on commit, as today.
9. **Preview-safe code.** As with Unity's `SHADERGRAPH_PREVIEW`, preview
   units define `TUA_PREVIEW`. Authors can stub game-only code behind
   `#ifdef TUA_PREVIEW`, and the LÖVE validator still checks the real path.
10. **Budgets come first.** One WebGL context, an atlas, visible-only
    rendering, change-driven updates, and animation only while a preview
    depends on `time` and reduced motion is off. Context loss, compile
    failures and a missing GPU show a message and never block editing.
11. **Start from a scene that shows the effect.** The first picture uses a
    colorful sprite and nonzero inputs. Each guessed value is labeled
    **Sample**, because an unsent LÖVE uniform reads zero. This replaces zero as
    the starting value in decision 7. Fidelity tests keep setting their sprite
    and inputs explicitly.
12. **Desktop LÖVE decides what can be previewed.** If desktop LÖVE accepts a
    shader, the core adapts a preview-only copy to GLES and reports what would
    fail on mobile or web. The GLSL file never changes, and `gles` validation
    still reports the original code.

## Probe contract

`shader_graph::probe(source, graph, options) -> Probe` builds the
instrumented source. `options` names the function (effect, position or a
helper call site), the preview-uniform literals and the define set.

- **Instrumentation.** For every previewable value in the function, insert
  `if (tua_probe == k) return tuaShow(<value>);` immediately before the
  statement that uses it. Use the local itself after a declaration. Values
  are pure expressions copied from exact byte ranges, so evaluating them
  early gives the value the statement sees. Refuse values containing
  assignments, increments or calls with `out` parameters.
- **Branches and loops.** A value inside an `if` is shown only where that
  branch runs. Other pixels fall through to a final
  `return tuaNoValue(uv);`, a hatched pattern. Inside a loop, the preview
  shows the first iteration and the card says so. Unity and Godot have no
  equivalent, because their graphs have no control flow.
- **Helpers and subgraphs.** Inside a helper body, write to a global
  `tua_probeValue` and set `tua_probeHit` instead of returning. The probe
  is armed only at the call site chosen in the breadcrumb, using a flag set
  around that statement. `effect` returns the captured value. Recursion and
  helpers called from several places without a chosen instance are refused.
- **Painting values** (`tuaShow`). Follow Godot: `float` shows gray, `vec2`
  shows RG, `vec3` shows RGB and `vec4` shows RGBA over a checkerboard.
  `int` and `bool` become float, `Image` is sampled at `uv`, and matrices are
  refused.
  - **Signed** maps −1…1 to 0…1.
  - **Range check** stripes values below 0 or above 1.
  - NaN and Inf always paint magenta.
- **Vertex stage.** `position()` values render on a subdivided grid with
  LÖVE's default pixel stage. A probe of a varying shows the interpolated
  pixel read next to the vertex value.
- **Drafts.** Unconnected drafts preview through the chain planner with
  their current values. They show "Connect to preview in context" when an
  input is missing.
- **Defines.** As with Unreal's **Preview State**, the probe takes a define
  set for user `#ifdef` blocks, alongside `TUA_PREVIEW` and
  `LOVE_GAMMA_CORRECT`. The default comes from the authored source.
- **Result.** The probe returns the instrumented source, the selector index
  of each card and port, the runtime inputs (name, type, default, origin and
  game-side send sites), the preview literals, and the stage units from
  `shader_compile_units`. It also returns refusals with readable reasons.
- **Validation.** Every probe must also pass the existing LÖVE validator on
  `desktop` and `gles`. A probe that LÖVE rejects is a core bug.

## Rendering pipeline

| Owner | Responsibility |
| --- | --- |
| `tua-core` `shader_graph::probe` | Instrumented source, selector map, runtime inputs, preview literals, refusals. |
| `tua-lsp` | `probe` option on `tua/shaderGraph`, read-only and versioned like `previewChain`. |
| Extension host | Forward requests. Resolve custom assets to workspace-only webview URIs. Persist preview settings and test sets in the layout file. Add `img-src ${cspSource} blob:` to the content security policy. Read `t.gammacorrect` from `conf.lua` when it is a literal. |
| `preview/renderer.js` | One WebGL context, the program cache, sprite textures, LÖVE blend, filter and wrap state, atlas rendering, context-loss recovery. |
| `preview/sprites.js` | Square, circle, five-point star and rounded square on a 2D canvas at the device pixel ratio, plus checkerboards. |
| `preview/scheduler.js` | Visible-only work, frame budgets, invalidation and the animation clock. |
| `preview/panel.js` | The Preview tab, scene settings, runtime inputs, test sets and copy image. |
| Canvas cards | Overlay thumbnail, eye toggle, port chooser, and Updating, Paused, Unavailable and First iteration states. |

- **Atlas.** Each frame, draw all visible thumbnails of a function into one
  atlas framebuffer, one quad per card with its own `tua_probe` value. Copy
  the regions into the card overlays with `drawImage` from the WebGL canvas,
  with no `readPixels`.
- **Invalidation.** Keep two counters, as Blender does. A probe counter
  changes on text and graph edits and triggers a recompile. A scene counter
  changes on sprite, input and literal-drag changes and only redraws. When
  an edit arrives mid-frame, drop the stale frame instead of showing it.
- **Scheduling.** Render on change, at most once per animation frame, within
  a 4 ms budget per frame. Animate only previews whose probe reads `time`.
  Pause while the webview is hidden or the window loses focus. Use
  `KHR_parallel_shader_compile` when available so compilation never blocks
  typing.
- **Cache.** Keep up to 16 programs, keyed by a hash of the probe source and
  the define set, and evict the least recently used.

## Milestones

Use the `wave`, `stage-link` and astronaut fixtures. Record the test name and
result beside each checkbox before checking it, as in the authoring plan.

### M14A · Probe contract

- [x] Instrument pixel `effect` functions with selector returns, branch
  fall-through, loop first-iteration and refusals, and list externs and
  uniforms as runtime inputs. Verified by `cargo test -p tua-core --lib
  shader_graph::probe`: wave, branch and loop, refusal, requested-node,
  GLSL 3, include and all 16 example shaders.
- [x] Compile every example probe as LÖVE GLES pixel and vertex units with
  glslang (`example_probes_compile_as_gles_units`, run with `--ignored`).
- [x] Add an LSP contract test for the request, selectors by node ID,
  malformed options and stale versions
  (`shader_graph_probe_returns_love_wrapped_units_with_selectors_by_node_id`).
- [x] Render probes in stock LÖVE and compare the painted float, signed,
  vec2 and single-channel values with values computed directly at the
  center pixel (`probes_paint_the_values_love_computes`, `--ignored` with
  `TUA_LOVE_BIN`).
- [ ] Seed runtime inputs from annotations and literal `shader:send` sites
  (with M14F), preview unconnected drafts through the chain planner, and
  compile probes of the 36 presets and catalog examples.

### M14B · LÖVE-equivalent renderer

- [x] Compile the probe's GLES units with WebGL 1 or 2, using LÖVE's default
  vertex stage for pixel-only shaders. Set the built-in uniforms and the
  `ConstantColor` attribute from the scene
  (`editors/vscode/src/shader-graph/webview/preview/renderer.js`).
- [x] Match LÖVE's draw state: blend factors from `Graphics::setBlendMode`
  including `alphamultiply`, the `love_ScreenSize` orientation for screen
  and Canvas, linear or nearest filtering, wrap modes, and unpacking images
  without premultiplication or color-space conversion. Verified by
  `test/unit/shader-preview.test.js`.
- [x] **Fidelity gate for the examples.** `SHADER_PREVIEW_CATALOG` renders
  all 17 shaders in `examples/features/src/assets` with WebGL on
  `player.png` at `time` 1.7 to a Canvas target and compares 64 RGBA samples with stock LÖVE
  within 2/255; none are refused. It found and fixed three renderer bugs:
  the Canvas target now uses LÖVE's `ortho(0, w, 0, h)` projection; GLSL
  1.00 units run in a WebGL 1 context so `OES_standard_derivatives` works
  (WebGL 2 does not offer it to `#version 100`); and Pixel Color shows probe
  errors instead of drawing without a program.
- [x] Extend the gate to the 36 presets (each preset's own `source` from
  the language server's catalog) and to the `add`, `subtract`, `screen` and
  `replace` blend modes on partly transparent output: 57 shaders match. It
  found that `replace` keeps blending on (`SRC_ALPHA, ZERO` under
  alphamultiply), now fixed.
- [x] Compare on varied pixels. The gate first used a white sprite with
  every input at zero, where 30 of the 53 examples and presets draw one flat
  color, so a skipped blur or wave would have passed. It now fails when a
  comparison is a single color, and falls back to white only when
  `player.png` gives a flat result (`sdf-hex-badge`). `subtract` is exempt:
  on a cleared target it leaves nothing, in LÖVE too.
- [x] **Finding: `color-tiles.glsl` depends on the driver.** Its
  `fract(sin(phase) * 43758.5453)` changes completely when a driver fuses
  the multiply-add in `phase`, so 7 of 64 samples differ from LÖVE. The gate
  requires three quarters of that shader's samples to match, and all of them
  for every other shader.
- [x] Extend the gate to the nearest filter on a textured sprite
  (`SHADER_PREVIEW_ASSETS`, player.png and detail.png) and to the screen
  target (`SHADER_PREVIEW_SCREEN`: `love-inputs.glsl` and
  `screen-print.glsl` against a LÖVE window read with
  `captureScreenshot`).
- [ ] Gamma-correct mode. The renderer does not model `t.gammacorrect`
  (sRGB framebuffer and textures, `gammaCorrectColor` on vertex colors), so
  the preview matches LÖVE's default only.
- [ ] **Finding: `vertex-wave` cannot link on strict GLES drivers.** Its
  `extern number time;` is read by both stages, and LÖVE declares vertex
  floats `highp` and pixel floats `mediump` on GLES. GLSL ES requires one
  precision, so WebGL (ANGLE) refuses to link it, as strict mobile drivers
  may. The preview explains the refusal, and the gate proves that
  `extern mediump float time;` links and matches LÖVE. Decide whether the
  preset should emit that declaration, and whether `gles` validation should
  report cross-stage precision mismatches, since glslang does not.
- [ ] Recover from context loss and show compile errors with a copyable
  message mapped to user lines by the preamble's `#line` marker. The
  renderer handles both; a host test is still needed.

### M14C · Embedded node previews

- [x] Draw overlay thumbnails above cards with an eye toggle, plus **Show
  previews**/**Hide previews** for the selection and **Show all
  previews**/**Hide all previews** in Selection actions, each one layout
  write. Visibility is stored in the layout file only. Verified by
  `SHADER_PREVIEW_CARD`, `SHADER_PREVIEW_TOGGLE` and `SHADER_PREVIEW_ALL`
  (17 thumbnails).
- [ ] A port chooser for multi-output cards, and a thumbnail atlas.
  Thumbnails already share one WebGL context.
- [x] Refresh after text and graph edits, undo and redo with the same
  versioning as Code Preview, and show **Updating** instead of a stale
  result. Verified by `SHADER_PREVIEW_EDITS`.
- [x] Give each thumbnail a screen-reader name, for example "Preview of
  Sine, float". The toggle is a keyboard-reachable button and **P** stays
  Code Preview. Verified by `SHADER_PREVIEW_CARD`.

### M14D · Preview tab

- [x] Add **Preview** beside **Inspector** and **Controls**. It follows the
  selection, pins with **Pin** or Ctrl/Cmd+Shift-click (Ctrl/Cmd-click
  already adds to the selection), returns to the latest selection when
  unpinned, and **Show card** selects and centers the previewed card.
  Verified by `SHADER_PREVIEW_PANEL`.
- [ ] Cycle a multi-output card's ports by repeating the pin gesture.
- [x] Background (checkerboard, dark or light), play/pause and speed for
  `time`, a single-channel display and Signed. Pixel Color passes through
  `tuaProbe_final`, which is the identity unless a display mode is set, so
  the fidelity gate still holds. Verified by `SHADER_PREVIEW_PANEL` and
  `SHADER_PREVIEW_FIDELITY`.
- [x] **Save image…** instead of Copy image, because VS Code's clipboard
  API is text-only. It writes the raw framebuffer (the values a LÖVE Canvas
  holds) with a small exact PNG encoder (`src/shader-graph/png.js`).
  Verified by `SHADER_PREVIEW_IMAGE` (64 RGBA pixels equal stock LÖVE).
- [x] Zoom (Fit, 2×, 4×, pixelated) and Range check (`tuaProbeRange`:
  orange above 1, blue below 0, NaN and infinite stay magenta) on every
  preview. Verified by `SHADER_PREVIEW_RANGE`.
- [x] **Live update** (on by default) and **Refresh now**, as in Unreal.
  Off keeps the last probe on every preview, labeled "Out of date"; values
  the old probe lacks ask for a refresh. **Play** covers animation.
  Verified by `SHADER_PREVIEW_LIVE`.

### M14E · Scene and sprites

- [x] Offer the built-in sprites, and the Tint, Target, Blend and Filter
  settings with LÖVE's names. Tint is verified against `setColor` by
  `SHADER_PREVIEW_PANEL`.
- [x] Offer **Custom asset** from the project's images, limited to the
  source folder, with a missing-asset state. Verified by
  `SHADER_PREVIEW_ASSETS` (player.png as the sprite matches stock LÖVE).
- [x] Add Size, Quad and Wrap settings with the meaning of the draw's
  scale, `newQuad` and `setWrap`. Shaders that repeat an image with sides
  that are not powers of two use a WebGL 2 context, since WebGL 1 draws it
  black; with derivatives, which need WebGL 1, the preview explains the
  limit. Verified by `test/unit/shader-preview.test.js` and
  `SHADER_PREVIEW_QUAD` against stock LÖVE.
- [ ] Add a Gamma correct setting (with M14B's gamma-correct mode).
- [ ] Choose each card's scene automatically (sprite, texture or grid) and
  allow per-card overrides.
- [x] Keep the preview sprite distinct from uniform `Image` inputs: the
  sprite is a Scene setting, inputs belong to test sets.

### M14F · Manual test sets and live literals

- [x] List runtime inputs with typed editors for numbers, vectors and bools.
  Seed values from literal `Shader:send` and `sendColor` sites
  (`tua/shaderGraph` with `sends: true`, read from source and never
  evaluated) and mark each origin: test set, code site, non-literal code
  site, or not sent. Verified by `send_literals_seed_numbers_bools_and_small_vectors_only`,
  `shader_graph_sends_list_literal_values_from_game_modules` and
  `SHADER_PREVIEW_SETS`.
- [x] Color swatches for `vec3`/`vec4` inputs sent with `sendColor` or
  named like a color; alpha stays numeric. Verified by
  `test/unit/shader-preview.test.js`.
- [x] `Image` inputs from the project's images (the same asset inventory
  as Controls' texture picker, re-validated under the source folder on
  every read), saved per test set as `{ image }` paths, with a missing-file
  state and `love.graphics.newImage` in **Copy as Lua**. Images decode with
  `createImageBitmap` without premultiplication or color conversion, like
  LÖVE. Verified by `SHADER_PREVIEW_ASSETS` against stock LÖVE.
- [x] Add, rename, duplicate, delete and switch named sets, saved as
  `testSets` in the layout file (at most 16 sets of 64 values). **Copy as
  Lua** writes `shader:send` calls. Verified by
  `test/unit/shader-preview.test.js` and `SHADER_PREVIEW_SETS`.
- [x] Turn the literals under an edited number field into preview uniforms,
  so dragging or typing a value updates every preview without recompiling.
  Commit once on release through the existing edit path; Escape cancels.
  Only the edited field's literals are tuned (`tune`, at most 8), in a second
  program prepared when the field gains focus. The main program keeps the
  authored constants, because compilers can fold a constant differently from
  a uniform, for example `pow(x, 2.0)` of a negative `x`. `const`
  initializers, loop headers and macro arguments
  keep their constants and update on commit. Verified by
  `tuned_literals_become_uniforms_wherever_their_value_is_shown`,
  `literals_glsl_needs_as_constants_are_not_tuned`,
  `tuned_example_probes_compile_as_gles_units` (glslang),
  `tuned_values_match_an_edited_literal_in_love` (stock LÖVE) and
  `SHADER_PREVIEW_DRAG`.
- [x] Tune literals in `position()` and in helpers both stages compile. Each
  uniform is declared beside the one function that reads it, so it exists
  in every unit that compiles the function, including under `#ifdef VERTEX`.
  Every RGB swatch (card, Controls, preset) previews while its picker is
  open and commits one edit when it closes. Draft cards are not in the GLSL
  until they are connected, so they have nothing to preview. Verified by
  `tuned_literals_reach_both_stages_next_to_their_function`,
  `tuned_two_stage_values_match_an_edited_literal_in_love` (stock LÖVE),
  `SHADER_PREVIEW_SWATCH`, `SHADER_PREVIEW_STAGES` and
  `SHADER_PREVIEW_PRESET`.
- [x] Never write GLSL from the preview, never send values to a game, and
  never package the layout. `SHADER_PREVIEW_SETS` checks the GLSL bytes, and
  builds skip `.tuashader` files (`crates/tua-cli/src/source/mod.rs`).
  `shader-package.py` saves a layout with visible previews and a `time` test
  value: the package stays byte-identical and the running game does not
  rebuild or reload.

### M14G · Helpers, stages and defines

- [x] Preview inside helpers at a chosen call site. Helper values write a
  captured global on their first evaluation at the selected site
  (`tuaProbeSite`, -1 for the first call per pixel); each call from
  `effect()` is marked `(tuaProbe_site = n, call)` with two insertions so
  nested calls and calls inside returns keep their offsets; every
  `effect()` return shows the capture, after evaluating any helper calls in
  the returned value. The Preview tab's **Call site** picker chooses the call.
  Verified by `helper_values_are_captured_at_numbered_call_sites`,
  `helper_calls_inside_returns_keep_their_markers`,
  `helper_probes_paint_each_call_site_in_love` (stock LÖVE) and
  `SHADER_PREVIEW_HELPERS`.
- [x] Preview helpers in two-stage shaders. The probe's uniforms and
  painters join LÖVE's header in both units, before `#line 1 1`, so a shared
  helper compiles wherever the user's `#ifdef` blocks put it. Only calls from
  `effect()` are numbered for a shared helper. Verified by
  `shared_helpers_are_captured_in_the_pixel_stage`,
  `example_probes_compile_as_gles_units` (glslang, now with every helper
  value), `helper_probes_paint_each_call_site_in_love` (stock LÖVE) and
  `SHADER_PREVIEW_HELPERS`.
- [x] Choose the call site when drilling in. Opening a helper from a call
  shows that call on its cards and in the Preview tab; opening another helper
  from there keeps it. Each entry in `sites` lists every helper its call
  runs. Verified by `SHADER_PREVIEW_HELPERS`. On the 1,000-node typing
  fixture, medians stay within 3 ms of the previous build.
- [x] Preview `position()` values on a grid mesh. Show a stage wire's
  vertex value and interpolated read side by side. A vertex value is captured
  unpainted and passed through a varying, and `effect()` paints it when
  `tuaProbeStage` is 1; `position()` still returns the authored value, so the
  mesh takes the shader's shape. Helpers only `position()` runs are captured
  too. Several `position()` definitions get `POSITIONS` and no eye toggle. Vertex previews draw
  16 × 16 cells with a margin; pixel values keep a sprite's 4 corners unless
  **Mesh** says otherwise. **Vertex Position** rules the mesh over the shape,
  and a selected stage wire shows dots at each vertex beside the pixel read.
  Verified by `vertex_values_reach_the_pixel_stage_unpainted`,
  `helpers_only_position_runs_are_captured_per_vertex`,
  `several_position_functions_explain_why`,
  `helper_probes_paint_each_call_site_in_love` (stock LÖVE) and
  `SHADER_PREVIEW_VERTEX` (against a stock LÖVE `Mesh`). Typing medians on the
  1,000-node fixture are unchanged.
- [x] Keep stages, wires and previews beside other directives. One `#define`
  used to remove every function from a guarded shader. `shader_graph` now
  resolves types for display beside any directive except `#include` and
  redefined stage or type names; `edit_graph` keeps the strict rule, so no
  connection edit became possible. Constant macros such as `PI` have a type,
  and a value using another macro takes the type its declaration or return
  requires. Values whose macro assigns are refused. The Preview tab names each
  `position()` it cannot read. Verified by
  `other_directives_keep_stages_and_types_readable`,
  `other_directives_never_enable_a_connection_edit`,
  `redefined_stages_types_and_includes_stay_unread`,
  `other_directives_keep_previews_in_both_stages`,
  `conditional_entry_functions_explain_why`,
  `probes_beside_other_directives_paint_in_love` (stock LÖVE) and
  `SHADER_PREVIEW_DIRECTIVES`.
- [x] Add a define-set picker for user `#ifdef` blocks, and add
  `TUA_PREVIEW`. Checked macros and `TUA_PREVIEW` go into LÖVE's preamble
  before the `#line 1 1` marker, so user lines and the file are unchanged;
  each define set compiles its own cached program. The choice is per
  session and preview-only (it does not drive validation). Verified by
  `SHADER_PREVIEW_DEFINES`.

### M14I · Useful first picture

Opening any shader should show what it does before the author changes a setting.

- [x] **Sample picture** is a built-in sprite and the default: several hues, a
  light-to-dark ramp, sharp edges, fine detail, and transparent and partly
  transparent areas. **Square** stays in the Sprite menu. Unsent `Image` inputs
  stay white, as in LÖVE.
- [x] Each input starts from the active test set, then a literal `shader:send`,
  then the shader's default, then a sample labeled **Sample · LÖVE reads 0 until
  sent**. The field names its source.
- [x] `preview/test-sets.js` picks samples from the type and name. A code site
  whose value is not a literal also gets a sample and keeps its link.

  | Input | Sample |
  | --- | --- |
  | Image or texture size | The sprite's size in pixels |
  | Screen, canvas or resolution size | The size of each preview in pixels |
  | `time` | 1 until **Play** runs the clock |
  | A color, by the existing name rule | Orange, alpha 1 |
  | Other `float` | 0.6 |
  | Other `vec2`, `vec3`, `vec4` | Different values between 0 and 1 |
  | `int`, `bool` | 3, true |

- [x] **Reset to zero** stores zeros in the active test set. **Copy as Lua**
  copies the values shown, samples included.
- [x] The Preview tab explains a flat Pixel Color: "One color everywhere. Try
  another sprite or change the inputs." It reads the pixels once after drawing
  settles, never during playback or a drag, and never for thumbnails.
- [x] Cards use literal `shader:send` values before the Preview tab opens.

**Result.** 120 of the 143 shaders that drew before show more than one color
with no setting changed, up from 12, and 198 of all 251 that draw now. The goal
was 130. Ten of the remaining 23 are one family of card shaders that need a
sprite-atlas layout and a hover position. The others are mostly 3D, skinning,
shadow and light-data shaders. Sample rules for one family would not help other
authors, so these show the one-color message instead.

### M14J · Wrong or stale results

- [x] `sampler2D` counts as `Image` in types, the `effect()` signature and
  inputs. Precision words in the signatures of `effect()` and `position()` are
  accepted too. Edits keep the author's spelling.
- [x] Unsent `sampler2D`, `CubeImage`, `ArrayImage` and `VolumeImage` inputs
  are white, as in LÖVE.
- [x] While GLSL is incomplete, the last picture stays, dimmed and labeled "Out
  of date". Clearing it, as first planned, would blank every preview during
  ordinary typing.
- [x] Errors take the place of the image.
- [x] Inner values no longer break a working shader: not with an image named
  `texture`, an input only `position()` reads, an array declared without a
  value, or a helper that returns nothing or an array under `glsl3`.
- [x] One noise shader took over 40 s with about 150 values requested. See M14M.
- [x] Sprites use LÖVE's vertex order, so `gl_VertexID` matches.

**Result.** 11 drawn shaders differ from LÖVE. M14N finds the cause of each.

### M14K · Desktop LÖVE GLSL

Desktop LÖVE compiles older shaders as GLSL 3.30, and its own GLES 3 header has
the same mode (`LOVE_GLSL1_ON_GLSL3`). The probe returns a second, desktop
program built with that header. The editor compiles the GLES program first and
uses the desktop one only when GLES fails, so shaders that already worked are
unchanged. The header covers runtime loop limits, arrays, changing indexes, the
`f` suffix and an image named `texture`. The rest is adapted in the probe source
only, on the same line:

- [x] Whole numbers become floats where GLSL 3.30 converts them: `x * 2` is
  `x * 2.0`, and an `int` expression is `float(n)`. This covers operators,
  assignments, returns, arguments, built-ins and macro bodies. An expression
  whose type is unknown is left alone.
- [x] Number and vector defaults leave the probe and become the input's
  starting value. Stock LÖVE keeps the default of an unsent extern, and the
  trial matches it.
- [x] A loop without a fixed end stops after 20,000 steps. Without this, an
  input of zero reset the GPU and spoiled every later drawing.
- [x] After a GPU reset, the preview waits for an edit or **Refresh now**.
- [x] The Preview tab shows the GLES compiler's first complaint as a note:
  "Won't compile on mobile or web, line 12: …".
- [x] Values such as `x * 2` have a type and a preview. Their sockets stay
  read-only, so no new connection becomes possible.

**Result.** All 84 shaders that did not compile now draw, and 77 match LÖVE.
GLSL bytes are unchanged.

### M14L · More shader forms

- [x] `void effect()` previews what it writes to `love_PixelColor`, or to
  `love_Canvases[0]`.
- [x] Let the author choose another canvas. See M14M.
- [x] Shaders with only `position()` draw through LÖVE's default pixel stage.
- [x] Say when a custom vertex attribute has no data in a sprite. See M14M.
- [x] Preview shaders that declare `attribute` or assign a `varying` outside
  `#ifdef VERTEX`. See M14M.

### M14M · Findings from the second run

- [x] **Slow compile.** The noise shader passed 40 s on every uncached compile.
  Each value that calls a helper was copied into an `if`, and drivers inline
  every call, so the program grew several times at each level of helpers: 21
  values took 9 s and 44 values over 40 s. `tuaProbe_at(index, here, value)` now
  records such a value around the author's own expression, and `tuaProbe_take`
  records the others without a branch. The same 146 values compile in 1.8 s.
  A value that `?:`, `&&` or `||` may skip keeps its copy. 24,176 inner values
  of the trial shaders draw the same as before, with none different. Another
  2,266 could not be compared, including this shader's, which the old program
  never finished compiling.
- [x] **Loops in `glsl3` shaders.** The 20,000-step limit covers their GLES
  program too. A loop also counts as unbounded when its step is an input or
  zero, or its body changes the index.
- [x] **GPU reset.** **Refresh now** and the next edit start a new context, since
  a browser may never restore the old one. Verified by `SHADER_PREVIEW_RESET`,
  which loses the context on purpose.
- [x] **Only `position()`.** LÖVE compiles the author's code in the vertex stage
  alone, and so does the preview now. This draws shaders with an unguarded
  `attribute` or `varying` assignment, as 3D libraries write them.
- [x] **Globals that start from a uniform** are set at the start of `effect()`
  and `position()` in the desktop program.
- [x] **Fix for mobile and web.** `portable_edit` writes out the conversions from
  M14K in the author's file, after a review that compiles the result. It changes
  59 of the 255 trial shaders. Stock LÖVE draws all 59 exactly as before, and
  36 then compile as GLES. The rest need a change the edit should not make, such
  as an extern default, an array or a loop limit.
- [x] **Canvas** chooses which of `void effect()`'s canvases to draw.
- [x] The Preview tab names vertex attributes that a sprite lacks, and says when
  the main texture is an `ArrayImage`, `CubeImage` or `VolumeImage`.

**Result.** All 255 shaders that LÖVE compiles draw, and 244 match it. The other
11 are explained under M14N. 200 show more than one color with the editor's
defaults.

### M14N · The last 11 shaders that differ from LÖVE

Changing only the suspected cause in each shader, then drawing it in LÖVE again,
confirmed these. None is a wrong preview, so the pictures stay as they are.

| Shaders | Cause | What the Preview tab does |
| --- | --- | --- |
| 2 | A variable is read before it has a value. WebGL starts it at 0; LÖVE does not. | Names the line and the declaration to write |
| 2 | An index of 16 into an array of 16, for white | Names the line |
| 3 | Division by an input that is 0. They match once it has a value. | Names the line and the input |
| 1 | The main texture is an `ArrayImage` | Says so, since M14M |
| 3 | Apple's OpenGL compiler folds `cos(0.5)` to 0.8782 instead of 0.8776, and noise magnifies it | Nothing: the preview is right |

- [x] **Set starting value** writes the missing value, with one undo step.
- [x] `pitfalls.rs` finds unset variables and divisions by inputs from the
  source. Code it cannot follow counts as setting the variable.
- [x] The `glsl3` and desktop programs check each array index as it runs. The
  Preview tab reads the result back once drawing settles.
- [x] Few false alarms. With the editor's default inputs, 5 of the 255 trial
  shaders get a note: the 2 unset variables and 3 array indexes. The third index
  shader happens to match LÖVE on the reference machine.

An exact match for the last three would mean copying one driver's rounding, so
they keep the correct value. With the numbers written out, two match LÖVE
exactly. The third also has a fine sparkle that magnifies rounding in a matrix
product, and matches without it.

### M14H · Qualify

- [x] **Animation.** A frame must stay under the 4 ms budget on the reference
  machine. Verified by `SHADER_QUALIFY_FRAMES`.
- [x] **Typing.** With 40 previews visible, rapid typing on the 1,000-node
  fixture must stay within the current p95 of the `shader-typing` suite.
  - Measured 2026-12-19 on the 1,000-node fixture, two splits, ms. No
    previews: split 0 median 113–115, p95 119–127; split 1 median 121–127,
    p95 129–135. Pixel Color only (the default): 114 / 121–128 and
    130.5–131 / 137–203. Every `effect()` value previewed
    (`TUA_TYPING_PREVIEWS=all`, 8 thumbnails per split) with synchronous
    compiles: 116.5–118 / 121–124 and 132.5 / 139–221.
  - The 200 ms spikes came from compiling on the main thread. Programs now
    compile with `KHR_parallel_shader_compile` and previews poll for
    completion, keeping their last image labeled Updating. Afterwards,
    every value previewed: 111–116 / 123–133 and 127–129 / 137–142, within
    noise of no previews.
  - Measured again with a release server, medians and p95 over 60 to 72
    samples per split, and 20 thumbnails on screen in each split, 40 in all.
    At the same zoom without previews: 105 / 115 and 121 / 134. With them:
    112 / 123 and 132 / 143. The first split meets the target. The second
    misses it by 8 ms, about half a frame at 60 Hz.
  - Waiting for a pause in typing before each probe, and leaving out the
    Updating label, did not change that beyond noise, so neither was kept.
  - Both splits share one thread, so work in the first delays the second. Every
    redraw gave the canvas new handler functions, which made React Flow update
    its store once for each. The canvas now keeps its handlers, the panels reset
    once per burst of typing, previews wait for an idle moment to compile, and
    **Updating…** shows only after 250 ms.
  - Measured on 2026-12-20 in two sets of runs that alternated between builds,
    p95 of the second split. First set, 60 samples each: 139 with 40 previews
    and 127 without, before the changes. Second set, 72 to 84 samples: 134 with
    40 previews after the changes. Without previews, the median of seven runs
    was 130 before and 123 after. Other programs were using the machine in the
    second set.
  - The second split still misses the target by about 4 ms, down from 12. The
    first split was at 118 with previews, against 115 without before the
    changes. The remaining gap, about a quarter of a frame at 60 Hz, was
    accepted on 2026-12-20.
  - One run of each build stopped because a typed value did not reach the
    document within 3 seconds. The cause is not known.
  - `SHADER_QUALIFY_FRAMES` animates at least 40 visible thumbnails: p95
    2.3 to 2.6 ms per frame on the main thread, about 30 frames per second.
    Before, every mounted card drew, 227 of them, at 9.9 ms and 7 frames per
    second. Thumbnails outside the view now wait until they scroll back.
- [x] Every requested node gets a selector or a reason, and helper bodies
  have no eye toggle. The typing check found loop counters in helpers that
  showed a toggle but got no answer from the probe.
- [x] **Robustness.** Test context loss, rapid undo and redo, reopening and
  multiple splits. Verified by `SHADER_PREVIEW_RESET`,
  `SHADER_QUALIFY_HISTORY`, `SHADER_QUALIFY_REOPEN` and
  `SHADER_QUALIFY_SPLITS`.
- [ ] A real GPU-watchdog hang. It can freeze the whole screen, so it needs a
  spare machine. Loops stop after 20,000 steps, and the recovery after a reset
  is tested by losing the context on purpose.
- [x] **Accessibility.** Test reduced motion, high contrast, keyboard-only use,
  narrow splits and screen-reader names. Verified by `SHADER_QUALIFY_NAMES`,
  `SHADER_QUALIFY_KEYBOARD` and `SHADER_QUALIFY_DISPLAY`. This found fix buttons
  that showed when they had nothing to fix, and **Whole** cut off in the
  narrowest panel. No screen reader was run.
- [x] Repeat the installed VSIX checks from M8, and keep the preview playground's
  steps current. On 2026-12-19 the `shader-qualify`, `shader-preview`,
  `shader-graph`, `shader-stages`, `shader-typing`, `shader-validation`,
  `shader-find`, `shader-notes` and `shader-authoring` suites, the catalog, the
  36 presets in stock LÖVE and both package comparisons passed against one
  installed package on macOS arm64. `shader-graph` and `shader-stages` each
  timed out once on a busy machine, then passed every repeat. `make ci-check`
  passed on the same source.
- [x] Update [Shaders](../../tooling/shaders.md), [LSP](../../tooling/lsp/index.md), the extension README
  and the changelog, then move W39, W40 and `Preview` to Verified.

## Improvements elsewhere in the Shader Graph

The probe and renderer are useful beyond thumbnails. Each item below is
independent and can follow M14C.

- **Preset and palette thumbnails.** Render the 36 presets on the chosen
  sprite in the preset picker. Render the G04 operation examples in the
  palette and Inspector, so **Noise** shows noise rather than text.
- **Wire and Find previews.** Hovering a wire shows a small preview of the
  producer's value. Find results (G01) show a thumbnail for each match.
- **Value debugging.** NaN, Inf and out-of-range highlighting is available on
  every preview. These are common shader bugs that neither the validator nor
  Code Preview can show.
- **Stage wires (M13).** Previewing a varying shows "interpolated, not
  recomputed per pixel" side by side with the vertex value.
- **Faster tuning.** Live literals (M14F) also apply to Controls fields and
  inline card fields, so every numeric edit has immediate visual feedback.
- **Moving inputs.** Done on 2026-12-20 for `float` and `int` inputs: time, sine,
  there and back, loop and on and off, with the `Tween.easing` curves. Still
  open: curves drawn by hand, and moving one part of a vector.
- **Game hand-off.** **Copy as Lua** test sets and seeding sets from
  `shader:send` sites connect the graph to game code without a live session.
  Godot's **Copy/Paste Parameters** is the model.
- **Cost hints.** Unreal's **Stats** is the model. Report static counts per
  stage from the projection: texture samples, transcendental operations,
  loops and helper calls. They are labeled as estimates, not GPU timings.
- **Rendering coverage.** The fidelity gate renders the GLES units LÖVE
  would use on mobile, adding a render-level check to the existing
  compile-only `gles` validation, for presets and catalog examples.
- **Documentation.** The same renderer produces deterministic images for
  the docs and README screenshots.

## Testing and developer experience

- Add `make shader-preview-test` for core, LSP and webview unit tests, and a
  `shader-preview` real-server suite for the walkthrough and fidelity gate.
- Unit-test without a GPU:
  - instrumentation, selector maps and refusals;
  - `tuaShow` mappings;
  - sprite drawing;
  - scheduler invalidation;
  - program cache eviction;
  - test-set persistence and **Copy as Lua** output.
- Run the local shader test set (`internal/shader-corpus/run.sh`, with its own
  README) after each of M14I–M14L. It reports how many shaders draw, match LÖVE
  and show more than one color. The folder is Git-ignored because the shaders'
  licenses differ, so `make ci-check` does not use it. For each bug it finds,
  commit a small shader written for that test, without naming the original.
- Run the fidelity gate with stock LÖVE (`TUA_LOVE_BIN`) and the VS Code host.
  Report it separately when either is unavailable.
- Add preview steps to the `internal/shader-stages-playground` README so the
  feature can be tried by hand.

## Risks

| Risk | Mitigation |
| --- | --- |
| Desktop WebGL computes `mediump` as `highp`, unlike mobile LÖVE | Compare with desktop LÖVE. Offer a labeled Mobile precision approximation. |
| Early evaluation differs from evaluation in place | Copy only pure expressions, refuse side effects, and label branch and loop previews. |
| Gamma, premultiplication or orientation mismatches | Pin LÖVE's state in M14B and cover it in the fidelity gate. |
| Many thumbnails cost too much | One program per function, an atlas, visible-only rendering and a frame budget. |
| User code hangs the GPU | Rely on the browser watchdog, recover from context loss and disable the probe until it is edited. |
| A sample value looks like the game's value | Label its source beside the field, and offer **Reset to zero**. |
| Adapting desktop GLSL changes the result or hides a mobile problem | Compare every adapted shader with stock LÖVE, list each adaptation, and keep `gles` validation on the original code. |
| Users mistake the preview for the game | Label it "Preview · not the running game" and point to stock LÖVE. |

## Out of scope

love.js or any LÖVE runtime in the editor; paired game previews and runtime
mutation (W41, W42); 3D meshes and lighting; multi-pass or Canvas chains,
except the [two fixed draws of bloom](recipes.md#r3-bloom);
texture generation and uploads (W27). The read-only API and MCP boundaries
are unchanged: previews never run project Lua and never apply edits.

## Open questions

- Should card previews default to on for small graphs, as in Unity? This plan
  turns on only **Pixel Color**.
- Should the define-set picker also drive validation diagnostics, or stay a
  preview-only setting?
