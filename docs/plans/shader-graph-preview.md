# Shader Graph preview plan

**Proposed.** This plan decides the deferred W39 (local node probes), W40
(preview settings) and `Preview` rows of the
[authoring inventory](../../editors/vscode/test/shader-graph-inventory.csv).
W41 (paired game preview) and W42 (apply to a target) stay deferred.

Start with one interaction on `examples/features/src/assets/wave.glsl`. Turn on
the preview of the **Sine** card. Its thumbnail shows the grayscale wave that
`sin(uv.y * 20.0 + time)` produces over a square. Select **Pixel Color**, open
the **Preview** tab in the side panel and choose the **Star** sprite. The star
shows the finished wave distortion. Press play beside `time`: both previews
animate, while the GLSL, the undo history and the saved file stay unchanged.

## What other editors do

| Editor | Per-node preview | Main preview | Runtime inputs |
| --- | --- | --- | --- |
| Unity Shader Graph | A collapsible preview on most nodes. [Preview Mode Control](https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Preview-Mode-Control) chooses 2D, 3D or Inherit. Collapse and expand all previews from the context menu. A [Preview node](https://docs.unity.cn/Packages/com.unity.shadergraph@7.4/manual/Preview-Node.html) shows a large preview at one point when node previews are collapsed. | [Main Preview](https://docs.unity3d.com/Packages/com.unity.shadergraph@16.0/manual/Main-Preview) renders the whole shader on a primitive or custom mesh and updates as the graph changes. | Property defaults drive previews. Time animates. |
| Unreal Material Editor | Per-node thumbnails, plus [Start Previewing Node](https://dev.epicgames.com/documentation/en-us/unreal-engine/previewing-and-applying-your-materials-in-unreal-engine), which shows one node's output in the viewport. Only one node at a time. | A viewport with built-in and custom meshes. | Parameter defaults. Realtime preview is a toggle. |
| Blender | [Node Wrangler](https://docs.blender.org/manual/en/4.4/addons/node/node_wrangler.html) connects a node to the output to preview it. Blender 4.0 moved compositor previews to an [overlay above each node](https://wiki.blender.org/release_notes/4.0/vfx/). Shader-editor thumbnails were [proposed](https://projects.blender.org/blender/blender/pulls/110065) and exist as add-ons such as [Node Peek](https://extensions.blender.org/add-ons/node-peek/). | The 3D viewport. | Values come from the scene. |
| Godot VisualShader | [`output_port_for_preview`](https://docs.godotengine.org/en/stable/classes/class_visualshadernode.html) opens one output port's preview on a node. | A [material preview](https://docs.godotengine.org/en/stable/tutorials/shaders/visual_shaders.html) pane toggled from the toolbar. | Uniform defaults. |

Tua adopts the shared pattern: an opt-in thumbnail on any card with a
previewable output, one larger preview that follows the selection or a pinned
card, simple preview shapes, and default values for anything the game would
normally supply. As in Godot, a card previews one chosen output port. As in
Unity, the large preview can show any card, not only the final output. Tua does
not add 3D meshes, lighting, or a mandatory Preview node.

## Decisions

1. **Render in the webview with WebGL, not love.js.** LÖVE's GLSL is a thin
   dialect over GLSL ES. Tua already validates every shader against the `gles`
   target. A small, Tua-owned LÖVE compatibility header defines `Image`,
   `number`, `extern`, `Texel`, `love_ScreenSize`, `VaryingTexCoord`,
   `VaryingColor`, `MainTex` and the matrices the catalog supplies. It then
   calls `effect` from `main`. Use a WebGL 1 compatible subset so the preview
   matches the GLES path, and use a WebGL 2 context when available. Stock LÖVE
   remains the reference: the preview is a design aid that a fidelity gate
   keeps honest, not a second validator.
2. **The core writes probe shaders.** `tua-core` already owns projection,
   chains and emitted GLSL, so it generates the probe for a card output. The
   webview never assembles GLSL from labels. This keeps one semantic resolver
   ([architecture](../architecture.md)) and reuses the exact byte ranges, the
   chain planner and the catalog.
3. **Previews are embedded and opt-in.** Any card whose output has a
   previewable type gets an eye toggle and a thumbnail under its ports. A
   **Preview** tab joins **Inspector** and **Controls** in the side panel. The
   tab follows the selection or a pinned card. The **Code Preview** card keeps
   showing text and gains no rendering. No new canvas node is required. The
   palette's deferred `Preview` entry becomes "pin this card in the Preview
   tab", which covers the reference pass-through node without adding GLSL.
4. **Runtime values come from manual test sets.** The preview never connects
   to a running game. Anything the game sends, such as `time`, externs and
   uniform textures, is listed in the Preview tab with editable values.
   Named sets (for example "Night" and "Hit flash") are saved in the optional
   `.tuashader` layout file, never in GLSL or packages.
5. **Sprites are the preview scene.** Choose **Square**, **Circle**, **Star**,
   **Rounded square** or **Custom asset**. The sprite is drawn as the texture of
   the `effect` image (`MainTex`), with tint as vertex color, over a
   checkerboard, dark or light background. A custom asset is a workspace image
   picked through the existing project-texture picker. The preview sprite is
   distinct from uniform textures, which have their own inputs (W40).
6. **Budgets come first.** All thumbnails share one WebGL context. They render
   only when visible, on change, and animate only while they depend on `time`,
   the panel is visible and reduced motion is off. Context loss, a compile
   failure or a missing GPU shows a message and never blocks editing.

## Architecture

| Owner | Responsibility |
| --- | --- |
| `tua-core` `shader_graph::probe` | Build a probe for `(node, output)`: the full source with `effect` replaced by a function that runs the statements up to the node and returns a visualization of its value. Report the stage, type, visualization mode, runtime inputs (name, type, default, origin) and refusals. Reuse `preview_chain` for draft chains. |
| `tua-lsp` | Add `probe: { node, output, signed }` to `tua/shaderGraph`, read-only and versioned like `previewChain`. Stale or refused requests return the existing error codes with a readable message. |
| Extension host (`index.js`) | Forward probe requests. Resolve a custom asset to a webview URI inside the workspace only. Persist preview settings and test sets in the layout file. Add `img-src ${cspSource} blob:` to the content security policy and nothing else. |
| Webview `preview/renderer.js` | One WebGL context, the LÖVE header, a program cache keyed by probe hash (LRU, 32 programs), sprite textures, framebuffer rendering and copying into thumbnail canvases, context-loss recovery. |
| Webview `preview/sprites.js` | Built-in sprites drawn on a 2D canvas at the device pixel ratio: square, circle, five-point star, rounded square. |
| Webview `preview/panel.js` | The Preview tab: large render, pin, sprite and background pickers, runtime inputs, test sets, play/pause, speed and copy image. |
| Canvas cards | The eye toggle, thumbnail, port chooser for multi-output cards, and Updating, Paused and Unavailable states. |

### Probe contract

- **Pixel stage first.** For a node inside `effect`, emit the globals
  (uniforms, externs, varyings, helpers) unchanged. Replace `effect` with a
  function that keeps its parameters and runs its top-level statements up to
  and including the node's statement. It then returns the visualized value.
  Refuse nodes inside branches, loops or macros with "Preview inside a branch
  is not supported yet" rather than guessing control flow.
- **Visualization.** `float` shows gray, `vec2` shows RG, `vec3` shows RGB and
  `vec4` shows RGBA. `bool` and `int` are converted to float. `Image` is
  sampled at `uv`. Matrices are refused. A **Signed** toggle maps −1…1 to
  0…1, which is useful for `sin`.
- **Vertex stage later.** `position()` cards render a subdivided grid with the
  original pixel stage. This depends on M14E.
- **Drafts.** An unconnected draft previews through the chain planner with its
  current values. It shows "Connect to preview in context" when a value is
  missing.
- The probe source must pass the existing LÖVE validator for `desktop` and
  `gles`. A probe that LÖVE rejects is a core bug, not a preview limitation.

## Milestones

Use the `stage-link`, `wave` and astronaut fixtures. Each milestone names the
test to run before its box is checked, following the authoring plan's
evidence convention.

### M14A · Probe contract

- [ ] Generate probes for `float`, `vec2`, `vec3`, `vec4` and `Image` outputs
  of pixel cards, operations and drafts. Return runtime inputs with defaults
  from annotations, such as `/*tua:control=0.625*/`, and declared initializers.
  Refuse branch, loop, macro, matrix and vertex cards with readable reasons.
- [ ] Validate every probe from the 36 presets and the catalog examples
  against LÖVE desktop and GLES in `cargo test -p tua-core --lib
  shader_graph::probe`. Add an LSP contract test for the request, the refusals
  and stale versions.
- [ ] Render a probe in stock LÖVE and compare it with the expected value at
  sample pixels. Reuse the `catalog_love_readback` harness.

### M14B · LÖVE-compatible WebGL renderer

- [ ] Implement the renderer and header. Cover `Texel`, `Image`, `extern`,
  `number`, `love_ScreenSize`, `love_PixelCoord`, `VaryingTexCoord`,
  `VaryingColor`, `MainTex`, `TransformMatrix`, `ProjectionMatrix`,
  `TransformProjectionMatrix`, `NormalMatrix` and `ConstantColor`. Refuse
  names outside the catalog's supplied list.
- [ ] Match LÖVE defaults: top-left origin for `screen`, linear filtering,
  clamp-to-edge wrapping, premultiplied alpha blending over the background,
  and LÖVE's gamma behavior with gamma correction off.
- [ ] **Fidelity gate.** In the real VS Code host, render the 36 presets, the
  catalog examples and `wave.glsl` with WebGL. Render them in stock LÖVE too.
  Compare 64 interior samples per image within 2/255. Record any operation
  that cannot match and keep it refused until it does.
- [ ] Handle context loss, compile errors and a missing WebGL context with a
  visible, copyable message. Never throw into the graph's render loop.

### M14C · Embedded node previews

- [ ] Add an eye toggle to every previewable card and **Show all previews** /
  **Hide all previews** commands. Store visibility per card in the layout file
  (layout-only, no GLSL). Default to off, except for **Pixel Color**.
- [ ] Choose the previewed output port on multi-output cards, like Godot's
  `output_port_for_preview`.
- [ ] Refresh after text and graph edits, undo and redo with the same
  versioning as Code Preview. Show **Updating** while a probe is stale and
  never display a result from an older version.
- [ ] Describe the thumbnail for screen readers, for example "Preview of
  Sine, float, grayscale". Keep the toggle keyboard reachable and leave the
  existing **P** shortcut for Code Preview.

### M14D · Preview tab

- [ ] Add **Preview** beside **Inspector** and **Controls**. Follow the
  selection, or pin a card, as in Unity's Main Preview and Unreal's Start
  Previewing Node. Show which card and port are previewed and jump to it.
- [ ] Add zoom (fit, 1×, 2×), a background choice (checkerboard, dark, light),
  play/pause and speed for `time`, and **Copy image**. Keep the tab usable in
  narrow splits and high contrast.
- [ ] Map the palette's `Preview` entry to "pin in the Preview tab".

### M14E · Preview scene and sprites

- [ ] Offer **Square**, **Circle**, **Star**, **Rounded square** and **Custom
  asset**. Pick custom assets with the existing project-texture picker,
  limited to the workspace, and show a missing-asset state.
- [ ] Add a tint (vertex color) and the sprite size in pixels, which drives
  `love_ScreenSize` and `screen`.
- [ ] Keep the preview sprite separate from uniform textures. A uniform
  `Image` gets its own input in M14F.
- [ ] Add a subdivided grid scene for `position()` previews with the original
  pixel stage.

### M14F · Manual test sets

- [ ] List every runtime input: externs and uniforms, LÖVE-provided values
  and uniform textures. Use typed editors: number, vector, color, bool and
  image (sprite or workspace image). Seed values from annotations and
  initializers and mark them **Default**.
- [ ] Save named test sets in the layout file. Add, rename, duplicate,
  delete and switch sets. Switching updates every preview immediately.
- [ ] Never write GLSL, never send values to a game and never package the
  layout. Compare GLSL bytes and package hashes before and after editing sets
  with `shader-package.py`.

### M14G · Qualify

- [ ] **Performance.** Rapid typing on the ~1,000-node fixture must stay
  within the current p95 of the `shader-typing` suite with 40 previews
  visible. Each animated frame must stay under 8 ms on the reference machine.
  Previews must pause while the webview is hidden.
- [ ] **Robustness.** Test context loss, a shader that hangs the GPU watchdog,
  rapid undo and redo, reopening, and multiple splits of the same document.
- [ ] **Accessibility.** Test reduced motion (no autoplay), high contrast,
  keyboard-only use, narrow splits and screen reader names.
- [ ] Run the installed VSIX checks from M8, and add the preview
  interactions to the stage-wire playground README.
- [ ] Update [Shaders](../shaders.md), [LSP](../lsp.md), the extension README
  and the changelog. Move W39, W40 and `Preview` to Verified in the inventory.

## Testing and developer experience

- Add a `make shader-preview-test` target for the core, LSP and webview unit
  tests, and a `shader-preview` real-server suite for the host walkthrough
  and the fidelity gate.
- Unit-test the header, visualization mapping, sprite drawing, program
  cache eviction and test-set persistence without a GPU.
- Run the fidelity gate with stock LÖVE (`TUA_LOVE_BIN`) and the VS Code
  host. Report it separately when either is unavailable, as the authoring
  plan does for other host checks.

## Risks

| Risk | Mitigation |
| --- | --- |
| Dialect gaps between LÖVE GLSL and WebGL, such as non-constant loops, derivatives and texture LOD | Refuse until the fidelity gate passes. Request `OES_standard_derivatives` when a shader uses derivatives. |
| Color mismatches from gamma, premultiplied alpha or Y orientation | Pin the LÖVE defaults in M14B and test them in the fidelity gate. |
| Cost of many thumbnails | Use one context, visibility culling, an LRU program cache and change-driven rendering. |
| A GPU hang from user code | Rely on the browser watchdog, recover from context loss and disable the offending probe until it is edited. |
| Users mistaking the preview for the game | Label it "Preview · not the running game". Point to stock LÖVE for verification. |

## Out of scope

love.js or any LÖVE runtime in the editor; paired game previews and runtime
mutation (W41, W42); 3D meshes and lighting; multi-pass or canvas chains;
texture generation or uploads (W27). The read-only API and MCP boundaries are
unchanged: previews never run project Lua and never apply edits.
