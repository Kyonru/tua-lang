---
icon: lucide/workflow
---

# Shader Graph authoring plan

**Proposed follow-up to the [two-way editing plan](index.md).** Start
with one working interaction on `examples/features/src/assets/wave.glsl`.
Drag **Sine** from the palette onto empty canvas, type `0.5` on the card,
then drag its output to the final **Multiply** card’s **B** input. The text
editor and both graph splits should immediately show the same unsaved edit.
On the canvas, Tua’s **Code Preview** node should show `sin(0.5)` when you
select Sine.

## How to follow the inventory

Use `editors/vscode/test/shader-graph-inventory.csv` from the repository root.
Filter by milestone, then batch. Each row records the reference behavior,
Tua’s starting point, a source location, an acceptance check and a place for
evidence. The baseline includes the working-tree implementation on top of
`86d46e76`. Checking out that commit alone will omit the implementation.

| Milestone | Rows | Start after | Deliverable |
| --- | ---: | --- | --- |
| M1 | 15 | Current wave workflow | Empty-canvas drop, inline editing, first wire and a Code Preview node |
| M2 | 80 | M1 | Typed sockets, connections and stage boundaries |
| M3 | 3 | M2 | Selection, clipboard and safe removal |
| M4 | 17 | M2 | Extern toggle, controls and texture bindings |
| M5 | 9 | M3 and M4 | Reusable selections and custom functions |
| M6 | 108 | M2, plus M4 for texture bindings | Five batches of shader operations |
| M7 | 40 | M1 for fixtures, then each recipe’s dependencies | Four template workflows and 36 verified presets |
| M7B | — | M7 | Rebuild the astronaut entirely through graph controls and compare rendered pixels |
| M7C | — | M7B | Find existing cards and navigate to their GLSL ranges |
| M8 | 3 | Exercise throughout, finish after M1–M7 | Diagnostics, file workflow and release evidence |
| Later | 8 | Separate scope decision | Seven workflows and the rendered Preview node |

The [future editor milestones](#future-editor-milestones) track proposals
from four other editors separately. Their G IDs leave the pinned Feather
inventory, its counts and the M8 release criteria unchanged.

- **Workflows** use IDs W01–W46. W04, W05 and W06 separately cover an empty
  drop, drag feedback and cancellation, and a drop onto an existing card.
- **Nodes** use the 201 reference type IDs across 21 categories. At review,
  23 had palette actions, 51 had source cards, 41 had related presets and 86
  had no equivalent. A related preset still needs a separately usable node.
  Of 200 reference palette entries, two are exclusive to subgraphs.
  `SubgraphInstance` is generated. The root count of 198 includes the
  deferred `Preview` node. Keep Tua-specific actions available.
- **Presets** use IDs P01–P36. All 36 names exist in Tua. Seven have similar
  intent, ten differ in controls and nineteen differ in behavior. Compare
  every recipe, including the seven with similar intent.

Keep `baseline` fixed. For each row, move `state` from Pending to In progress
to Verified. Record the test name and result or reproducible host evidence in
`evidence`. Use Blocked with a reason when a gate cannot run. Protect existing
behavior, build or extend missing behavior, and document intentional Tua
adaptations. A Verified adaptation must explain the difference. Leave Later
rows Deferred. Reconcile new reference revisions in a separate inventory change.

The comparison pins Feather Studio at
[2b43a16e](https://github.com/Kyonru/feather/tree/2b43a16e8f7ec2230125df48d4ab5b662747edce/apps/studio/src/tools/shader-graph).
Use its [node definitions](https://github.com/Kyonru/feather/blob/2b43a16e8f7ec2230125df48d4ab5b662747edce/apps/studio/src/tools/shader-graph/nodeDefs.ts)
and [preset definitions](https://github.com/Kyonru/feather/blob/2b43a16e8f7ec2230125df48d4ab5b662747edce/apps/studio/src/tools/shader-graph/presets.ts)
to check behavior. Implement operations in Tua with native LÖVE GLSL. Tests
must run without a Feather checkout or network access.

## Editing rules for every milestone

- The shared VS Code `.glsl` document owns authored values, functions and
  connections. The graph opens without writing. A source-changing gesture
  applies one version-checked `WorkspaceEdit` and follows document undo and
  redo. Render the accepted document snapshot in every view.
- Keep parsing, operation signatures, overloads, scope checks, preprocessor
  reasoning and source patches in `crates/tua-core/src/shader_graph.rs` and
  its modules. Extend `ports.rs`, `palette.rs` and `wires.rs` from one
  catalog. Include stable operation and port IDs, labels, types, defaults,
  stage restrictions, purity and supported edits. Resolve user helpers from
  the active snapshot. Avoid resending static catalog data on every keystroke.
- `crates/tua-lsp/src/server/shader_graph.rs` transports versioned snapshots,
  capabilities, proposals and refusal reasons. The controller in
  `editors/vscode/src/shader-graph/index.js` checks the URI and document
  version again just before applying. Reject superseded responses, stale
  selections and unresolved bindings. Never retry against a guessed range.
- React Flow handles interaction and display. Only send recognized operation
  IDs, bounded input values and validated graph references from the webview.
  Recheck every proposed edit in core. Preserve comments, line endings,
  evaluation order, shadowing, active and inactive directives and surrounding
  source. Leave ambiguous constructs as editable source blocks. Keep the
  single-invocation macro preview and all-configuration token proof.
- `.tuashader` remains optional layout only. Keep pan, zoom and palette
  preferences in editor state. Test every feature with automatic layout.
  No parameter, draft, helper, texture binding or runtime value depends on it.

## M1 · Place nodes, connect a wire and preview its code

**Installed regression.** Run `editors/vscode/test/real-server/suite/shader-graph.js`
with a real palette drag to blank space after panning and zooming. Cover both the wave
shader and a completely empty document. See the [walkthrough](../../features/shader-graph/editing.md#place-a-draft-and-preview-its-glsl).

- [x] Add a small core operation contract for Float Constant, Sine and Cosine.
  Test valid literals, invalid input, stale versions and exact replacement of
  the destination operand before adding the UI.
- [x] Mount an empty canvas. Route empty-pane drops through React Flow’s
  `screenToFlowPosition` using viewport client coordinates. Reuse placement for
  **Add at center**, the right-click picker and a keyboard path. Select and
  focus the new card, open the Inspector and preserve the viewport.
- [x] Keep **Apply to selection** and targeted drops. Sine on a float wraps the
  operand. Posterize on an eligible two-argument Texel wraps that sample.
  Show a drag preview and highlight eligible targets. Invalid cards, edges,
  overlays, foreign payloads, Escape, lost focus, a changed document and
  releases outside the canvas must leave no edit or extra card.
- [x] Add search counts, expand and collapse all, remembered categories and a
  starter choice for empty files. Require confirmation for Clear or replacement.
  Keep existing keyboard shortcuts, zoom, source reveal and minimap behavior.

**Draft lifetime.** Label disconnected nodes **Draft · connect to
write GLSL**. Hold them in the document controller so both splits see the same
values and positions. Drafts survive a hidden or recreated webview while the
document session is open. Show that closing the document discards unconnected
work. Offer explicit discard. Save writes only the authored shader. A draft
never marks the file dirty, writes a sidecar or adds an unused declaration.

Track the draft revision separately from the document version. A text edit
cancels the gesture and invalidates captured endpoints. Keep independent draft
values and require a fresh connection. Disable commits while the target is
malformed. Consume a draft only once the matching edit succeeds. A rejected
edit leaves it available. Undo restores the authored source without resurrecting
a duplicate draft. Keep draft discard separate from VS Code document history.

### Tua Code Preview node · W38

Keep Tua’s compact GLSL snippets on existing cards. For a closer look,
place a **Code Preview** node beside the operation you’re working on.
Selecting Sine shows `sin(0.5)`. Selecting Multiply shows the entire
multiplication, including the Sine call.

- [x] Drag **Code Preview** from the palette onto the canvas or choose
  **Preview Code** on an existing node with the mouse or keyboard. The
  palette version follows the current selection. The action on a card
  pins the preview to that card. Allow switching between those modes.
- [x] Use the selected node’s exact range in the current unsaved GLSL.
  Show the source line, syntax highlighting, **Copy Snippet** and **Open
  Source** on the preview node. Keep **Copy GLSL** available for the full
  document, including comments and inactive branches. A draft without a
  source range shows **Connect to write GLSL**.
- [x] Move, collapse or remove the preview like a canvas card. These actions
  affect only the view. A preview has no shader inputs or outputs, creates
  no GLSL, and never participates in compilation or document undo. Selecting
  the preview itself keeps its current target.
- [x] Refresh the snippet after text and graph edits, undo and redo. When a
  pinned target disappears or becomes ambiguous, show **Source unavailable**
  and offer reselection. Never display a different expression at the old
  offset. Keep diagnostics and editable source blocks on the owning cards.

**Exit test.** Type `0.5` into **Angle**, then connect to **B**. The complete
diff on the existing wave fixture must be

```diff
-    uv.x += sin(uv.y * 20.0 + time) * 0.01;
+    uv.x += sin(uv.y * 20.0 + time) * sin(0.5);
```

Check unchanged bytes before the wire, one undo and redo from opposite splits,
an unsaved text change back to `0.01`, and a competing edit between drag start
and release. Repeat with CRLF and a comment next to the operand. Save, close
and reopen without layout. The connected Sine must still be editable.
In the installed host, pin a Code Preview node to Sine and select Multiply.
The pinned snippet must still read `sin(0.5)`. Change the angle in the text
editor and check the snippet and **Copy Snippet** before saving. Unpin and
select Multiply again. Verify that removing the preview leaves GLSL bytes and undo
history untouched. Repeat during malformed typing, recovery and M8 rapid edits.

## M2 · Typed wires and reusable operations

- [x] First expose names, direction, type and keyboard-accessible labels on
  every supported socket. Test scalar math, vector constructors, split and
  combine, then shader inputs, Image sampling, matrices and stage outputs.
  Distinguish GLSL booleans from numeric masks. Support overloads explicitly.
- [x] Extend the M1 proposal to an acyclic chain of drafts. Resolve the whole
  reachable chain before writing. Check scope, dominance, stage, types and
  side effects. Refuse cycles, stale endpoints, cross-branch captures and
  writes that would reorder or duplicate evaluation. Bound graph depth and size.
- [x] Allow fan-out and named outputs. Use one scoped temporary when necessary
  and safe. Reconnect in a single patch. Disconnect to an explicit typed
  default or request a replacement. Preserve surrounding expressions.
- [x] Offer compatible endpoints from a port menu. Preview explicit bridge
  operations for combining, scaling, sampling, mixing and compositing. Show
  recipes only as their operations become available. Keep conversions visible.

**Verified workflow.** See [Connect typed sockets](../../features/shader-graph/editing.md#connect-typed-sockets).
The catalog check compares the live server with all 74 operation and boundary
rows. It exercises 117 input pairs plus the two authored stage returns. The
graphics test validates desktop and GLES and samples the center pixel on the
desktop host for each of 85 outputs, including M1 values and the sprite.
These are default-value checks. Preset image comparisons remain in M7.

**Exit test.** Wire UV through Split and Combine into Texel, share a result,
then reconnect one consumer. Verify exact text, independent output handles
and a single evaluation after reopening. Exercise a matrix and position in a
vertex shader. Test one incompatible type, stage and scope for each family.

## M3 · Select, copy and remove

- [x] Add select and pan modes, box and modifier selection, group movement,
  keyboard equivalents and focus handling for inline inputs.
- [x] Copy bounded, versioned fragments with internal edges. Paste and
  duplicate as offset drafts. Re-resolve external bindings and conflicting
  names in the destination. Reject malformed clipboard data.
- [x] Delete draft selections directly. Preview source deletions and edge
  removal with references and fallbacks. Refuse dangling uses, lost side
  effects and unsafe output deletion. Keep Cut atomic.

**Verified workflow.** The installed VS Code suite exercises box selection,
movement and keyboard focus in `exerciseSelection`. In `exerciseFragments`,
the test copies a Sine/Cosine pair into `effect`, reconnects its missing
parameter to `time`, then deletes, cuts and restores the result. Try the
[selection walkthrough](../../features/shader-graph/editing.md#copy-a-wired-selection). Clipboard
fragments contain typed draft operations and references. A source block
without a matching operation stays available as GLSL.

**Exit test.** Duplicate a wired selection into a different scope, repair an
unresolved reference and connect it. Check that moving the group changes only
layout and that deleting and undoing the copy preserves the original.

## M4 · Edit values and expose parameters

- [x] Keep the Code Preview node in place when opening, resizing or closing
  the Inspector or Controls pane. Preserve the viewport and pinned target.
- [x] Add grouped scalar, vector, boolean, mask, RGB and alpha fields on cards
  and in a resizable Controls pane. Respect declared steps, ranges and defaults.
  Keep unrestricted numeric editing for HDR values. Preserve untouched tokens.
- [x] **Expose as extern** previews a declaration and use replacements. Check
  for collisions, shadowing and external consumers. Show one shared card per
  binding with jumps to its uses. Demotion needs a value and a safe reference
  check. Warn about game-side `Shader:send` changes before rename or removal.
- [x] Derive controls from declarations and recognized recipes. Put explicit
  instance defaults in GLSL arguments. Show runtime-supplied uniforms as such.
  Exposing a literal cannot initialize a game uniform. Show the required
  binding and value before confirmation. Keep unknown metadata editable as
  source and omit unsupported inferred constraints.
- [x] Choose existing project textures through the asset resolver, distinguish
  sprite, extra Image and noise slots, and show the required game binding.
  Keep image generation, uploads and live texture previews outside this work.

**Verified workflow.** In the installed VS Code suite, `exerciseControls`
checks the pinned preview and viewport across resizing, creates every
parameter family, exposes two reads as one extern card and verifies a Luau
send warning. It edits offset X, RGB and alpha, rejects a missing image,
demotes the shared value and undoes each edit. Stock LÖVE drew the saved
shader using two images through ShaderScan with identical package bytes
with and without layout. See the [Controls walkthrough](../../features/shader-graph/editing.md#edit-values-and-expose-parameters).
The image picker supplies a game snippet. It stores no texture paths.

**Exit test.** Expose a scalar used twice, inspect the one extern card, use
a vector and a translucent color, then demote safely. Test shadowing, missing
textures and external sends. Run a saved example with two distinct images.

## M5 · Extract and reuse subgraphs

- [x] Infer incoming and outgoing values for a selection. Extract a named
  function and call with collision-free names. Support a return and typed
  `out` values where the call can be placed safely. Reject unsafe captures,
  recursion, early exits and mutations across the boundary.
- [x] Show boundary cards only inside helpers. Derive instance ports from the
  signature. Edit names, types, roles and defaults with a preview of affected
  calls. Require a complete safe rewrite or leave the signature in source.
- [x] Validate custom GLSL functions and show diagnostics before insertion.
  Keep unsupported `inout`, overloads and complex control flow editable in GLSL.
  Navigate nested calls with breadcrumbs and return to the original instance.
- [x] Use shared definitions or bindings for linked copies. Detach by cloning
  the required private dependency chain with fresh names, preserving unrelated
  calls and shared externs.

**Verified workflow.** The installed VS Code test `exerciseSubgraphs`
extracted two inputs and two results, changed a shared helper and detached
one call with its nested dependency. It returned to the exact instance,
connected its result by keyboard and reopened a fresh copy from GLSL alone.
It also rejected a duplicate name and recursion, inserted a corrected custom
function, dragged it from the palette and changed an explicit control
default. Every document edit was undone. The core suite rejects ambiguous
overloads. Stock LÖVE read back the private branch at 75% of the shared
result. See the [two-result example](../../features/shader-graph/stages.md#extract-a-helper-with-multiple-results).

**Exit test.** Extract two inputs and two results, instantiate twice, edit the
shared definition, detach one instance and change it independently. Reopen
from GLSL alone. Reject an ambiguous signature change without a partial edit.

## M6 · Expand the node library in five batches

**Batch A implemented.** The [Color and Composite walkthrough](../../features/shader-graph/nodes.md#color-and-composite-nodes)
covers all 26 operations. The real-server suite exercises 41 output connections
in `shader-colors.js`. Run `node editors/vscode/test/shader-graph-catalog.js target/debug/tua`
to check saved result channels. With a graphics session, run
`cargo test -p tua-core --lib catalog_love_readback -- --ignored --nocapture`
for desktop and GLES validation and RGBA readback in stock LÖVE.

**Batch B implemented.** The [billboard example](../../features/shader-graph/nodes.md#fake-3d-sprites)
combines UV, Effect and Fake 3D nodes. The same palette and reopen tests
cover 28 more operations and 39 outputs. The LÖVE readback gate includes
a non-square sprite, a separate two-cell atlas and a varying depth gradient.
The pixel-stage helpers target desktop and GLES shader validation. The
readbacks exercise the host graphics backend.

**Batch C implemented.** The [color tiles example](../../features/shader-graph/nodes.md#color-tiles-example)
combines Complex, Quaternion, Symmetry and Random nodes. The palette and
reopen checks cover 23 operations and 27 outputs, including the angle and
axis of a rotation, the three tiling outputs and paired RGB and HSV.
The LÖVE tests check signed math before framebuffer clamping, unit rotations,
tile boundaries and seeded values. The example also checks the color of each
tile across a 16 × 16 render. Random values may vary between graphics drivers.

**Batch D implemented.** The [screen-print example](../../features/shader-graph/nodes.md#screen-print-example)
combines Noise, Pattern and Halftone. Palette and reopen checks cover
15 nodes and 17 outputs. Render checks exercise square, triangular and
hexagonal tiles, scrolling, fractional pixel coverage, RGB screen
orientation, preserved alpha and repeatable frames at the same time.
LÖVE validates desktop and GLES shaders and renders on the host backend.

**Batch E implemented.** The [eclipse example](../../features/shader-graph/nodes.md#eclipse-example)
combines Pixel Perfect and SDF. Palette and reopen checks cover 16 nodes
and 20 outputs, bringing M6 to 108 nodes and 144 outputs. LÖVE tests
compare pixel masks, signed distances, hard and smooth combinations,
subpixel strips at three resolutions and the edited eclipse. Validation
covers desktop and GLES. Rendering uses the host graphics backend.

Complete each batch independently. Begin with operations needed by the next
preset batch, then finish the remaining rows in that family. Reuse supported
built-ins and helper definitions. Check helper identity and collisions before
reuse. Preserve user-modified helpers when inserting newer recipes.

| Batch | Families | Distinguishing checks |
| --- | --- | --- |
| A | Color, Composite | Linear and perceptual conversions, channel order, translucent blends and masks |
| B | UV, Effect, Fake 3D | Coordinates, sprite bounds, aspect ratio, derivatives and independent samplers |
| C | Complex, Quaternion, Symmetry, Random | Singularities, unit rotations, seams, seed repeatability and multi-output ports |
| D | Noise, Pattern, Halftone | Tiling, temporal stability, scale, independent color screens and aliasing |
| E | Pixel Perfect, SDF | Pixel centers, thin edges, distance signs, boolean combinations and strip masks |

**Exit test for each row.** Generate a minimal valid shader for the declared
stage, place the node through the palette, wire every output, edit a default
where available, reparse and reopen. Validate desktop and GLES targets and
compare a numeric result or sampled image under stock LÖVE. Record unsupported
profiles explicitly. A card with a matching title alone cannot pass.

## M7 · Qualify all 36 presets

**Implemented.** [Preset workflows](../../features/shader-graph/nodes.md#start-from-a-preset-or-apply-one-to-a-sample)
use the server's typed recipes. The `love build --presets` example
keeps the original wave fixture independent. The installed-host suite checks
the picker, dirty replacement, draft connection, stage insertion, texture
roles, reset and undo. Run `node editors/vscode/test/shader-presets-love.js`
after `cargo build -p tua-cli` with a graphics session. It consumes actual
server patches, reopens all 36 sources and layered variants, and verifies
the nine explicit control specifications.

The CPU fixtures in `test/shader-presets` use top-left pixel centers, nearest
clamped sampling, straight alpha, a 31 × 19 asymmetric ramp and an independent
64 × 7 noise image with a 65 × 33 sprite. They compare all RGBA channels
at 32 × 16 and 64 × 32 at 0 and 2 seconds. Halftone also uses 256 × 128.
The normal limit is 0.009 per channel. Dissolve allows 0.035 for float hash
rounding. Mesh comparisons permit one edge tie. Random tiles check a known
zero seed and the cell partition, HSV range and repeatability for other
seeds, whose sine rounding varies by GPU. Desktop and GLES validation run
in LÖVE. Readback uses the host graphics backend.

Start recording expected controls, topology and outputs during M1. Use **Wave**
as the first end-to-end preset as soon as the necessary operations land.
Keep the original wave editing fixture independent of the Wave template.
The CSV lists every preset’s component nodes, named controls where specified,
current differences and individual acceptance check.

| Batch | Count | Work in this order |
| --- | ---: | --- |
| P1 | 5 | Texture Pass, Wave, Hit Flash, Posterize, Opacity Fade |
| P2 | 11 | Fake 3D Billboard, Outline, Dissolve, Rim Glow, Pixelate, Chromatic Aberration, Twirl Portal, Rotating Texture, Tiled Offset, Texture Strength, Vertex Wave |
| P3 | 9 | Alpha Composite, Lab Complementary, Pixel Perfect Circle, Halftone Dots and the five SDF presets |
| P4 | 8 | Complex Power Warp, Quaternion UV Rotate, Symmetry Kaleidoscope, Random Color Tiles, Checker Flash, Pattern Whirl, Voronoi Energy, Truchet Tiles |
| P5 | 3 | Water Shimmer, Masked Water Shimmer, Texture Noise Water |

- [x] Derive the picker, standalone source and insertable helper from the same
  recipe. Keep the picker searchable. Preview replacement and protect dirty
  text. Support independent draft placement, direct sample wrapping and reset
  of a single instance. Reuse existing GLSL inputs when their bindings match.
- [x] Check all nine explicit control specifications, including vector and
  color defaults. For Wave test strength `0.025`, frequency `28`, speed
  `1.6`, both axes and the frequency factor on time. Test the five animation
  differences. Quaternion UV Rotate, Symmetry Kaleidoscope and Truchet Tiles
  need time. Checker Flash and Voronoi Energy should work without time.
- [x] Test 35 pixel recipes both standalone and layered. Exercise Vertex Wave
  separately with pixel pass-through and a subdivided mesh. Preview insertion
  into a document with existing stages and reject duplicate entry points.
  For Texture Noise Water use a second image with a different size.
- [x] Compare deterministic fixtures with independently established reference
  outputs. Use a color ramp, asymmetric UV grid, alpha edges and a separate
  noise image at two resolutions and multiple times. Fix seeds. Record the
  expected values, coordinate conventions and per-case tolerances before
  comparing. Check interior pixels and boundaries separately. Keep unverified
  visual differences open even if compilation and drawing succeed.

**Exit test.** Each preset has a source round trip, a controls check and a
recorded output comparison. New recipes affect future insertions only. Opening
an old shader must never migrate its source silently.

## M7B · Author the astronaut from a blank graph

This additional workflow leaves the original inventory counts unchanged.

- [x] Start an empty fragment, add Time through Controls and construct the
  scene through palette placement, inline values and compatible wires.
  Share `p` as a vector and as X and Y. Reuse RGB and alpha from both Wave calls.
- [x] Save, reopen through Luau and rename the subtraction on its card.
  Verify one undo restores the original shader. Check both the authored
  shader and the independent `preset-layers.glsl` reference for detached reads.
- [x] Run `love build --astronaut` from the built features example.
  Compare RGBA bytes against the reference at 256×256 and 480×320 at
  times 0, 0.75 and 2 seconds.

To repeat with a local VSIX and VS Code executable, run from the repository root.

```sh
export TUA_TEST_ASTRONAUT_OUTPUT="$(mktemp)"
TUA_REAL_SERVER_SUITE=shader-authoring TUA_TEST_VSIX="$vsix" VSCODE_EXECUTABLE_PATH="$code" node editors/vscode/test/real-server/run.js
node editors/vscode/test/shader-presets-love.js "$tua"
```

The host suite compares its saved document with `astronaut.glsl` after line
ending normalization. With no output override the LÖVE test renders the
checked-in example. See [Build and reuse a named vector](../../features/shader-graph/editing.md#build-and-reuse-a-named-vector).

## M7C · Find in Graph

- [x] **G01 · Find in graph.** Search projected cards, results, parameter
  cards, folded UV locals and drafts. Cycle between matching operations,
  show the owning function and line, reveal the exact expression and return
  to the previous camera. Refresh results as the unsaved text changes.
  This moves G01 forward from M9 without changing the inventory counts.

Run `node --test editors/vscode/test/unit/shader-find.test.js editors/vscode/test/unit/shader-flow.test.js`.
With the extension built and a Tua server available, run
`TUA_REAL_SERVER_SUITE=shader-find node editors/vscode/test/real-server/run.js`.
Set `TUA_TEST_VSIX` to the packaged extension for installed qualification.
The host test finds both Wave calls, jumps to reflection, renames it in the
buffer and searches a virtualized graph in two splits. See the
[Find in Graph walkthrough](../../features/shader-graph/workspace.md#find-a-node-in-the-graph).

## M8 · Qualify the installed workflow

**Verified on macOS arm64 with the VSIX from `5a87806e`.** The
[M8 qualification record](https://github.com/Kyonru/tua-lang/blob/main/benchmarks/shader-graph/m8.md)
includes the hashes, host versions, split-view measurements, startup
limitation and rendered results. All 275 in-scope inventory rows have
evidence. Eight Later rows were deferred at that revision. Repeat the installed checks
together against one package when qualifying a new build.

- [x] In real VS Code, open the same shader via static `.luau` and `.tua`
  references. Exercise M1–M7, keyboard-only placement and wiring, navigation
  between nodes and ranges, stage-specific errors on the affected nodes,
  copying raw validator errors separately from GLSL, and recovery from
  malformed text. Separate incomplete drafts from shader errors.
  Confirm a safe macro expansion and refuse a configuration-dependent one.
- [x] Repeat rapid typing and 20 overlapping requests on a shader of about
  1,000 nodes. Capture document versions, superseded responses, last keystroke
  to visible update in **both** splits, and stale edit rejection. Compare
  median and p95 over repeated runs with the pre-change build on the same
  host. Investigate any repeatable slowdown. Fail on any stale frame replacing
  a newer result, lost edit or wrong final version.
- [x] Save the graph-edited shader and draw it in stock LÖVE. Run build,
  watch, package and ShaderScan with absent, changed and invalid layout,
  including a project with `source = "."`. Compare GLSL bytes and whole
  package hashes across layout-only changes. Verify no layout file ships,
  no layout edit triggers shader reload and an actual GLSL edit does.
- [x] Put reusable overlap, layered preset and package comparisons in the
  repository test suites so a clean checkout can reproduce them. Keep local
  screenshots and machine-specific logs in `internal/`.
- [x] As functionality lands, update [Shaders](../../tooling/shaders.md),
  [LSP](../../tooling/lsp/index.md), the extension README, runnable examples and Unreleased.
  Run `tua fmt`, `tua fmt --check` and `tua check` in affected Tua projects.
  Finish with the full local gate and the separate installed-host checks.

### Commands from the repository root

Follow the contributor setup for native Luau and validators. Set
`TUA_LOVE_BIN` to stock LÖVE and `VSCODE_EXECUTABLE_PATH` to the VS Code
executable. Use the VSIX filename emitted by the build. The commands below
use the macOS and Linux binary name. On Windows, use `tua.exe`.

```sh
set -e
cargo test -p tua-core --lib shader_graph
cargo test -p tua-core --lib shader_validation
cargo test -p tua-lsp --lib shader
node --test editors/vscode/test/unit/shader-*.test.js
cargo test -p tua-cli --lib shaders:: -- --ignored
cargo test -p tua-core --lib catalog_love_readback -- --ignored --nocapture
make extension-package
out="$(mktemp -d)"
vsix="$PWD/editors/vscode/tua-1.0.0-alpha.vsix"
code --user-data-dir "$out/profile" --extensions-dir "$out/extensions" \
  --install-extension "$vsix"
unset TUA_TEST_VSIX
export TUA_TEST_INSTALLED_EXTENSION="$out/extensions/solenodontelabs.tua-1.0.0-alpha"
export TUA_TEST_SHADER_LOVE="$TUA_LOVE_BIN"
tua_bin="$TUA_TEST_INSTALLED_EXTENSION/bin/tua"
"$tua_bin" --version --json
(cd examples/features && "$tua_bin" fmt && "$tua_bin" fmt --check && "$tua_bin" check)
node editors/vscode/test/shader-graph-catalog.js "$tua_bin"
for suite in validation find notes typing; do
  TUA_REAL_SERVER_SUITE="shader-$suite" node editors/vscode/test/real-server/run.js
done
TUA_REAL_SERVER_SUITE=shader-graph TUA_TEST_SHADER_OUTPUT="$out/wave.glsl" \
  node editors/vscode/test/real-server/run.js
export TUA_TEST_ASTRONAUT_OUTPUT="$out/astronaut.glsl"
TUA_REAL_SERVER_SUITE=shader-authoring node editors/vscode/test/real-server/run.js
node editors/vscode/test/shader-presets-love.js "$tua_bin"
python3 -I editors/vscode/test/shader-package.py "$tua_bin" "$out/wave.glsl"
TUA_REAL_SERVER_SUITE=shader-stages TUA_TEST_STAGE_OUTPUT="$out/stage-link.glsl" \
  node editors/vscode/test/real-server/run.js
python3 -I editors/vscode/test/shader-package.py "$tua_bin" "$out/stage-link.glsl"
unset TUA_TEST_INSTALLED_EXTENSION TUA_TEST_SHADER_LOVE TUA_TEST_ASTRONAUT_OUTPUT
make ci-check
git diff --check
```

Each suite opens a fresh workspace and user profile. To test installation
from scratch for each suite, set `TUA_TEST_VSIX` to the absolute package
path instead of setting `TUA_TEST_INSTALLED_EXTENSION`. For timing comparisons,
run the catalog and typing suites against both packages on the same machine
with the same test scripts. Keep VS Code in the foreground during typing.

## Future editor milestones

M9 through M13 are implemented.
The sources below describe the reference
editors. Each checkbox describes a Tua adaptation and a test to run before
marking it complete. Record the test name or installed build and evidence
beside the ID. Keep the existing wire picker, Controls, tracing, insertion
feedback and branch framing as the baseline.

During M6, keep useful search terms and small input/output examples with
the catalog test cases. During M7, retain a layered preset with repeated
operations and a Vertex Wave mesh as fixtures. Reuse the M8 split-view,
layout, package and rendering checks for each later milestone it affects.

### M9 · Find and understand nodes

[M7C](#m7c-find-in-graph) covers G01.

- [x] **G02 · Isolate branch.** Temporarily hide unrelated cards in one
  split. Step to one of three uses of `uv.x`, isolate it and confirm only
  that path remains. Indicate hidden connections and diagnostics. Restore
  the original selection and camera without moving nodes in either split.
  Verified by `shader-discovery` and `shader-flow.test.js` (parallel wires and hidden diagnostics).
- [x] **G03 · Search by intent.** Extend the palette and compatible picker
  with shared synonyms, highlighted matches and keyboard completion.
  Search for `linear interpolation` to find Lerp. Keep incompatible ports
  out of the results. Accepting a suggestion only completes the query.
  Verified by `shader-discovery` and `shader-discovery.test.js` (Lerp, Tab and scalar-only ports).
- [x] **G04 · Node examples.** Give each supported operation an offline
  example with port types, units, valid stages and a small GLSL expression.
  Open Sine from the palette and Inspector. Check that both explain radians
  and show the same tested result for an input of zero. Browsing leaves the
  document and drafts untouched.
  Verified by `shader-discovery` (including Vertex Wave) and
  `shader_graph::chain::examples` (catalog coverage and shadowed built-ins).

References include Unreal's [graph search][ue-find] and [Hide Unrelated
Nodes][ue-ui], plus Unity's [Create Node search][unity-search] and
[Node Reference samples][unity-samples].

### M10 · Organize a dense canvas

- [x] **G05 · Arrange selection.** Offer automatic arrangement, alignment
  and even spacing for selected cards. Arrange a branch twice beside an
  unselected helper. The second pass should leave positions unchanged,
  with no overlaps or movement of the helper. Report when space is tight.
  Verified by `shader-organization` and `shader-organization.test.js`.
- [x] **G06 · Labeled frames.** Put a movable, resizable frame around a
  selection. Move the frame and remove it. Each member moves once and
  survives removal. No function, declaration or GLSL comment is created.
  Verified by `shader-organization` (pointer drag and resize) and `shader-organization.test.js`.
- [x] **G07 · Wire bends.** Add, move and remove a bend on one wire by
  pointer or keyboard. Route one use of UV around another card. Confirm
  that tracing, Code Preview and insertion work on either segment and
  target the same original input. Leave sibling wires alone.
  Verified by `shader-organization` (Code Preview and Cosine on both segments).
- [x] **G08 · Named reroutes.** After G07, let users fold a long wire into
  labeled endpoints. Jump between the producer and individual uses, then
  show the continuous wire again. Repeated labels in different functions
  must never redirect a connection.
  Verified by `shader-organization` and `shader-organization.test.js`.
  Run `TUA_REAL_SERVER_SUITE=shader-organization node editors/vscode/test/real-server/run.js`
  with the installed extension environment from M8. Run `shader-package.py`
  for the layout and archive comparison.

Use optional layout metadata for geometry and presentation labels only.
Derive all connections from the current projection. Ignore orphaned or
ambiguous decorations. Reopen with old, missing and malformed layouts,
verify direct wires still work and compare GLSL bytes and package hashes.

References include [Godot's selection arrangement][godot-editor],
[Blender Node Wrangler's alignment tools][blender-wrangler] and
[Unreal's comment boxes and reroutes][ue-organize].

### M11 · Change wiring without rebuilding a branch

- [x] **G09 · Mark a socket.** Mark an output, pan or search to a distant
  input, then finish the connection without holding the pointer down.
  Support keyboard use. Escape, a scope change or a stale endpoint must
  clear the mark without edits. Keep the existing direct drag available.
- [x] **G10 · Replace operation.** Offer compatible replacements with a
  port mapping. Change Sine to Cosine on a shared local. Keep the angle,
  consumers, comments and card position. Refuse a replacement that would
  silently drop an input, output or nondefault value.
- [x] **G11 · Swap inputs.** Exchange two compatible operands of Subtract
  in one action. Verify `a - b` becomes `b - a` and Undo restores the exact
  bytes. Refuse operands whose evaluation order could affect the result.
- [x] **G12 · Transfer consumers.** Preview every destination before moving
  a set of outgoing wires to another output. Move two of three uses and
  leave the third intact. If one chosen use is out of scope, stale or would
  form a cycle, refuse the whole change and identify the failing input.

Run `TUA_REAL_SERVER_SUITE=shader-rewire node editors/vscode/test/real-server/run.js`
with `TUA_LOVE_BIN` set to the stock LÖVE executable. The suite opens the
Luau reference, drives the graph, checks exact document changes and undo
and redo in the text split, and compares the four unsaved results with
hand-written shaders. Core tests cover refused edits and graph unit tests
cover draft-only changes. Alt/Option remains available for move-only drags.

References include [Unreal's connector marking][ue-ui], [Blender's node
replacement and link transfer][blender-edit] and [Node Wrangler's input
swap][blender-wrangler].

### M12 · Work across vertex and pixel stages

- [x] **G13 · Inspect varyings.** List each user-defined varying with its
  type, vertex writes and pixel reads. Navigate both ways in unsaved GLSL.
  Distinguish engine-provided values and show ambiguities across conditional
  branches. Check selection against the source after a rename.
- [x] **G14 · Pass a value between stages.** Start with a float or `vec2`
  and existing vertex and pixel entry points. Preview the declaration,
  vertex assignment and pixel use together. Require a valid write on every
  reachable path and reject name collisions, unsupported types and unsafe
  configurations. Leave the original expression in its stage unless the
  user explicitly requests a change.

Test G14 with an asymmetric UV gradient on a subdivided mesh. Compare
interpolated values at interior pixels with an independent LÖVE fixture,
validate desktop and GLES, then undo the entire change once. Include a
missing-write case and verify both splits remain byte-identical on refusal.

Verify G13 and G14 with
`TUA_REAL_SERVER_SUITE=shader-stages node editors/vscode/test/real-server/run.js`
and `TUA_LOVE_BIN` set to the stock LÖVE executable. The suite follows a
Luau reference and unsaved rename, rejects a missing write and a collision,
invalidates a stale preview, and checks a single undo and redo. It compares
64 interior samples on a 32-triangle mesh with an independent pair of
scalar varyings and validates desktop and GLES. Run
`cargo test -p tua-core --lib shader_graph::varyings` for scope, type,
conditional and exact source regressions.

References include [Godot's varying management][godot-varyings] and
[Unity's custom interpolators][unity-stages].

[unity-search]: https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Create-Node-Menu.html
[unity-samples]: https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Shader-Graph-Sample-Node-Reference.html
[unity-stages]: https://docs.unity3d.com/Packages/com.unity.shadergraph@17.0/manual/Custom-Interpolators.html
[ue-find]: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-material-editor-user-guide
[ue-ui]: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-material-editor-ui
[ue-organize]: https://dev.epicgames.com/documentation/en-us/unreal-engine/organizing-a-material-graph-in-unreal-engine
[godot-editor]: https://docs.godotengine.org/en/stable/tutorials/shaders/visual_shaders.html
[godot-varyings]: https://docs.godotengine.org/en/stable/classes/class_visualshader.html
[blender-edit]: https://docs.blender.org/manual/en/5.0/interface/controls/nodes/editing.html
[blender-wrangler]: https://docs.blender.org/manual/en/latest/addons/node_wrangler.html

### M13 · Edit shader stages on the canvas

- [x] **M13A · Structured guards.** Project a single matching entry in
  `#ifdef VERTEX` or `#ifdef PIXEL` as ordinary typed nodes. Keep source
  ranges, syntax view and undo intact. Leave ambiguous configurations in
  source. The `shader-stages` suite edits and undoes both guarded bodies.
- [x] **M13B · Stage regions.** Group Vertex and Pixel, label their inputs
  and outputs, and support independent focus and collapse. The
  `shader-stages` host test checks the other stage stays in place.
  `shader-stages.test.js` covers offsets, filtered wires and source reveal.
- [x] **M13C · Stage wires.** Drag a compatible vertex result to a pixel
  input, review the varying patch and apply it as one undoable edit.
  The `shader-stages` host suite covers cancellation, type filtering, unchanged
  stage placement, wire reconstruction on redo and rendered LÖVE output.

#### Remaining M13 work

Use [stage-link.glsl](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/stage-link.glsl)
for the first interaction in each milestone. Start with the unmodified file,
connect `gradient` to `band` and reopen the saved shader without a layout file.
The named wire should still identify its producer and destination.

- [x] **M13D · Manage existing stage wires.** Select the wire to inspect
  its type, vertex write and pixel uses. Follow either endpoint even when
  its stage is folded. Offer to reuse an equivalent varying for a second
  consumer. Preview a rename, a change of producer or the replacement of
  one read. Keep the other reads intact. Before removing a final write and
  declaration, prove they are unused and ask for confirmation. Preserve
  hand-written or conditional code whenever ownership is uncertain.
  Test two consumers, shadowed names, comments, cancellation, stale text
  and exact undo in both splits.
  Verified by `SHADER_STAGE_FOLDED`, `SHADER_STAGE_MANAGE_GUARDS` and
  `SHADER_STAGE_MANAGE` in `shader-stages`, and `shader_graph::varyings::manage`
  (shadowed reuse and rename, comments, exact replacement types, position routes).
- [x] **M13E · Build both stages from the palette.** Make the destination
  stage clear when dropping a node, opening the wire picker or navigating
  by keyboard. Explain unavailable inputs and show where interpolation is
  needed. Start with a pixel-only shader and preview adding a standard
  vertex entry before editing it. Recreate the sample through the graph.
  Extend compatible wires to `vec3` and `vec4` with explicit component
  choices. Refuse implicit casts, reversed links and paths without a
  guaranteed write. Compare each new type with hand-written GLSL in LÖVE.
  Verified by `SHADER_STAGE_BUILD`, `SHADER_STAGE_TYPES` and
  `SHADER_STAGE_REJECT`, and `shader_graph::varyings::link`. The rebuilt sample
  adds the vertex entry from the palette and passes `pos.xy` to `band`. The
  sample's `gradient` local is still typed in GLSL because the graph cannot
  yet declare a new vertex local from a draft.
- [x] **M13F · Trace and qualify the complete workflow.** Let Code Preview
  show the vertex expression, shared declaration and receiving pixel read
  on a selected stage wire. Distinguish interpolation from recomputation.
  Surface validator diagnostics at the relevant endpoint and offer source
  navigation. Test multiple simultaneous links, keyboard-only editing,
  focused and folded stages, narrow splits and high contrast. Verify that
  a rejected drag leaves positions, selection and GLSL unchanged.
  Verified by `SHADER_STAGE_KEYBOARD`, `SHADER_STAGE_TRACE`,
  `SHADER_STAGE_DIAGNOSTICS`, `SHADER_STAGE_FOLDED`, `SHADER_STAGE_NARROW`,
  `SHADER_STAGE_CONTRAST` and `SHADER_STAGE_REJECT`.

M13 was qualified on macOS arm64 against the working tree on `0d67b9cb`
(uncommitted), stock LÖVE and VS Code with the installed VSIX
(`6eb03a78…5148f2`; server executable `2a075e34…bd9eb7f`). `shader-stages`
passed in both development and installed modes. `shader-package.py` passed
for `wave.glsl` and for the graph-saved stage link written through
`TUA_TEST_STAGE_OUTPUT`, with and without `source = "."`: identical GLSL and
package hashes across layout-only changes, no reload for a layout edit and
exactly one reload for a saved GLSL edit.

To recheck or try M13 from the repository root:

```sh
make shader-stages-test        # core edits, LSP contract, webview usability, playground
make shader-stages-host-test LOVE=/path/to/love   # real VS Code walkthrough
make shader-stages-playground  # open internal/shader-stages-playground for hand testing
```

The playground README lists each interaction to try. Run `tua watch` and
`love build` in the playground to see saved graph edits reload. Rerun the
script with `--reset` to restore its shaders.

Extend `shader-stages` and its stock LÖVE pixel comparisons for each step.
Repeat the installed VSIX checks with rapid edits, undo, redo and reopen.
Compare GLSL and package bytes before and after layout-only changes, then
verify watch and ShaderScan reload exactly once for a saved source change.
Record the tested revision, commands and results before checking each box.

## Separate follow-ups

The [Shader Graph preview plan](preview.md) covers W39, W40
and `Preview` as M14, which are verified. W41 and W42 still require a separate decision on pairing
and live game controls. W44 covers Feather interchange.
W45 concerns a standalone shader bundle, distinct from existing game packaging.
W46 covers automation. Preserve Tua’s read-only API and MCP boundaries.
Texture generation and uploads from W27 also remain outside the authoring
release. Do not count these items as implemented by the editor milestones.
