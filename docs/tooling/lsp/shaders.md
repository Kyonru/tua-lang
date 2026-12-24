---
icon: lucide/workflow
---

# Shader editing and validation

Use the editor's GLSL features for shader graphs, uniform checking, compiler diagnostics and setup. Start with the [Shader Graph feature guide](../../features/shader-graph/index.md) for visual authoring.

[← Language Server overview](index.md)

## Shader Graph {#shader-graph}

Use **Tua: Open Shader Graph** on resolved shader paths or open a GLSL file with
the Shader Graph editor. The graph and text views share a single VS Code
document. Edit values on cards or in the **Inspector**, or drag an output to
a matching input. The Inspector shows the selected source range by line,
validator messages and typed draft ports.
Cards, sockets and wires use the [value colors](../../features/shader-graph/editing.md#connect-typed-sockets)
for the type reported by the graph. A component of a vector uses the scalar color.
[Find in Graph](../../features/shader-graph/workspace.md#find-a-node-in-the-graph) uses the current
projection, draft cards and the snapshot's source ranges. Each split has
its own search and camera. Shader Graph reads display labels and descriptions
from optional layout metadata and includes them in the local search index. Pending text edits invalidate the results before
a fresh snapshot arrives.
The editor [traces connections](../../features/shader-graph/workspace.md#trace-a-connection) using the wires
shown in the current view, including drafts and connected Code Previews.
Stepping through them and framing a branch with **F** use the current
canvas projection. **I** isolates the traced branch in one split and counts
hidden connections and diagnostics. These actions leave GLSL and layout unchanged.
The extension arranges selected cards using the displayed edges and card sizes.
It saves offsets in the optional layout without requesting a shader edit.
Frames store the label, padding and unique member keys in that layout. A
missing or ambiguous member hides the frame without hiding any cards.
A bend decorates a projected wire. The source, channel, receiving card and
input must still match. The server always receives the original operand ID.
Named reroutes use the same lookup. Navigation follows the current output
and uses. A label in layout metadata never establishes a connection.
Drag an output to empty canvas to search for a compatible node and connect
its chosen input. The shared draft leaves the document unchanged until you
connect the branch to a shader expression. For drafts with saved details,
the planner returns each operation’s ranges in the proposed replacement.
The extension matches those ranges to the resulting snapshot and keeps the
label and description in graph layout. The server receives no note text.

Drag a named **Shader Parameter** or a palette operation onto an input socket
or its label. Matching outputs connect directly. If several channels match,
choose one. A drop on a GLSL input uses the same version-checked edit as
wiring a card. Draft and Code Preview inputs keep the shader unchanged.
Palette and connection searches share local synonyms. Completing a query
with **Tab** makes no edit request. The palette uses the current snapshot's parameter sockets, function ports
and extern or uniform declarations. It follows the focused function and
refreshes on unsaved changes. [Try a parameter connection](../../features/shader-graph/editing.md#use-the-parameters-declared-in-your-shader).
The language server analyzes the unsaved buffer, resolves shared scalar
constants, matches built-in calls to named ports, and connects uniform reads
to unshadowed declarations. It supplies parameter labels for simple functions
and reports typed sockets for unambiguous GLSL expressions. A socket can
include `flow`, a pair containing the producer node index and output channel
(`out`, `x`, `y`, `z`, `r`, `g`, `b`, `a` or `rgb`). These links let the editor follow
unchanged local reads and stage inputs. The target remains the original expression
in the current snapshot. A recognized LÖVE global can carry a socket
`love` pair with its operation and output IDs, for example
`["screenSize", "width"]` for `love_ScreenSize.x`. Clients can request
the operation catalog once with `includeOperations`. The response includes
`examples` keyed by operation or preset ID. Each has an `expression`, a
`units` note and an optional `result` string. Read port types and stage
from the matching catalog entry. The server can identify a typed built-in
call or arithmetic expression with `socket.operation`. A numeric vector port
with `components` accepts that many space-separated float literals in the
draft's `values`. The server validates the count and each literal before
emitting a constructor. An exact catalog
helper has a `function.operation` ID. The compact graph uses its catalog
title and port labels, even when a preset uses the same name. Edit the GLSL
body and it becomes a regular helper. [UV transforms](../../features/shader-graph/nodes.md#uv-transforms),
[pixel effects](../../features/shader-graph/nodes.md#pixel-effects) and [Fake 3D](../../features/shader-graph/nodes.md#fake-3d-sprites)
bind the effect's image and coordinates by position. Sprite samplers pass
the image as an explicit argument in GLSL. Stacked Sprite Sample exposes
Atlas as a separate Image input in the palette.
[Complex and Quaternion](../../features/shader-graph/nodes.md#complex-numbers) math and
[seeded random values](../../features/shader-graph/nodes.md#seeded-random-values) work in both
shader stages. Symmetry operations use the pixel stage. Tiling Symmetry
exposes local UV, cell index and cell position on the same call.
[Noise, Pattern and Halftone](../../features/shader-graph/nodes.md#screen-print-example) are pixel
operations. Truchet Tiles uses a vec2 return and two float outputs for
Index and Mask. FBM Noise reuses Gradient Noise and Simple Noise. Halftone
Color reuses Halftone Mono. Recognition checks each dependency, including
its body and the spelling used at the call site.
[Pixel Perfect and SDF shapes and samplers](../../features/shader-graph/nodes.md#eclipse-example)
use pixel-stage coordinates or derivatives. Both SDF Boolean operations
also work in the vertex stage. One call produces Union as its return
value, followed by Intersect and Diff A-B as float outputs.

Multiple results use the return value and typed `out` arguments. A result
with `storage` points to its local declarator in this snapshot. Compact
view folds standalone storage into the matching socket. Syntax keeps it visible. Its `love` metadata
describes the GLSL symbol, compatibility alias and type. For operations
that can be inserted on a wire, `wireInput` names the port that receives
the existing expression. A single-input helper can advertise a matching
`wireType`. The `insertWire` action takes the receiving node ID and an
operation ID or `call:<name>` in `text`. It checks the current document
version, type and scope and proposes one patch for that branch.
The editor [previews the receiving input](../../features/shader-graph/editing.md#insert-a-node-on-a-wire)
from the displayed wire. Holding Alt or Option while moving a canvas card
keeps the existing connections and skips the insertion request.
A socket with `moveInput` identifies the operand index to leave behind
when moving an authored operation. The `moveWire` action takes the
operation ID in `from` and receiving operand ID in `node`. Core checks
both sites in the same block and returns one patch. A `chain` with
`insert: true` uses the receiving operand for the root’s open `wireInput`
and retains its remaining settings and links.
For standard LÖVE stage guards, typed functions and sockets keep their
original syntax indices, including the enclosing preprocessor nodes.

A function or `uniform` inside a stage block lists, in `outside`, the function
indices that cannot use it. A uniform's `shadowed` list includes them.

A `#define` that always stands for one value has its type in `macroType`. Each
use names the index of that definition in `constant`. A single number is a
numeric `preproc_arg` node with a `controls` entry, which can also have the type
`int`. A function macro that only calculates a value lists its inputs in
`parameters`, on its definition and on each call. Nodes inside an argument that
the macro does not use exactly once are `sealed`: they take no connection.
A macro that only chooses a precision has no type and no uses in the snapshot.

Sockets in a branch of an `#if` have that branch's node as their `block`. The
snapshot does not say which branches are active; the preview decides that from
its own defines.

`sourceWires` is `null` when the canvas can edit connections. Otherwise it
names the first directive that prevents this: its one-based `line`, the
`directive` text and a `reason`. An edit that a directive makes unsafe is
refused with a message that names the directive and its line.

The snapshot's `varyings` list groups names and candidate types with
`declarations`, vertex `writes`, pixel `reads` and `unresolved` references.
Each entry in those arrays indexes `nodes` in this snapshot only. `engine`
identifies LÖVE values and `conditional` flags preprocessor-dependent sites.
When `route` is present, `expression` carries the exact RHS text of the
single direct vertex assignment. A direct write of an offered position
component, such as `pos.xy`, routes to the position parameter and that
component's `channel`.

For shaders with both stages, `stageLink` provides vertex `sources` and
pixel `inputs` (snapshot node indices) or a refusal `reason`. Supported types
are `float`, `vec2`, `vec3` and `vec4` with explicit channels (`x`, `y`, `z`,
`r`, `g`, `b`, `a`, `xy`, `rgb`). Each source includes its `expression`,
`ty`, `channel` and optional producer `node` index. Match both endpoints in
the same snapshot. A varying's optional `route` pairs the producer index and
channel for a traceable direct write. Keep explicit nodes when the route or a
visible endpoint is missing. To preview, send `tua/shaderGraphEdit` with
`action: "passVarying"`, the offered expression as `from`, the destination
node ID as `node` and a fresh varying `name`. To rename, change producer,
replace one read, reuse an equivalent varying or remove an unused varying,
send `action: "manageVarying"` with a typed `varying` payload (`rename`,
`changeProducer`, `replaceRead`, `reuse`, or `remove`). `replaceRead` accepts
only a float literal, a vector constructor, or a visible name with an optional
swizzle whose type equals the varying's type. For pixel-only
shaders (unguarded or single `#ifdef PIXEL`), the snapshot sets
`canAddVertex: true` and `action: "addVertexStage"` previews inserting a
standard `position()` entry. The server checks every choice again and returns
one patch with `stageChanges` containing `declaration`, `assignment`,
`before` and `after`. Apply only after confirmation on the same document
version.

A catalog entry’s `replacements` lists operation IDs with a complete
positional input mapping and the same output IDs and types. Pass one in
`operation` with action `replaceOperation` and the original `node`. Core
rechecks the typed operation in the proposed snapshot before returning
a single token patch with `preserveSlots`.
The `swappable` flag on an operation describes compatible draft inputs.
For authored expressions use `socket.swappable`, which additionally checks
the operands for side effects. Send `swapInputs` with the operation’s `node`.
For `transferConsumers`, `node` is the original producer. Supply a `transfer`
object with its `output`, the new producer `from`, its `channel` and an
`inputs` array of 1–64 unique destination node IDs. The server checks
the existing reads and verifies the new bindings after the combined edit.
Errors identify the selected input by one-based index.
On a blank document, `startFragment` proposes a pass-through pixel stage.
A single-result draft in a `chain` can request a local with `resultName`.
The planner emits the declaration before the consumer and shares it across
whole-value and component wires. An initializer socket's `local` is the node
index of its declared name. Send `renameResult` on the initializer node with
the new identifier in `text`. Core verifies the declaration and all reads
before returning one edit. Ambiguous bindings and unsafe names are refused.
For a connected Code Preview, `tua/shaderGraph` accepts a `previewChain`
with a root output and its upstream draft nodes. It returns the document
version and GLSL `text` without an edit. Connecting the preview onward
uses the original source node and output in the regular edit request.
For rendered previews, `tua/shaderGraph` accepts `probe`, optionally with
`nodes` (node IDs to instrument; all previewable pixel values otherwise).
It returns the document version, `language` (`glsl1` or `glsl3`), and
LÖVE 11.5 GLES `pixel` and `vertex` units ready for WebGL. A pixel-only
shader gets LÖVE's default vertex stage, and a shader with only `position()`
gets its default pixel stage. `desktop` holds a second `pixel` and `vertex`
pair for shaders that those units reject but desktop LÖVE accepts. It needs
GLSL ES 3.00, converts whole numbers where desktop GLSL does, leaves out extern
defaults and sets globals that start from uniforms when the shader runs. Compile
it only when the first pair fails. In `glsl3` shaders and in `desktop`, a loop
without a fixed end stops after 20,000 steps. `portable` says whether the
`portable` edit below has changes to offer. `canvases` counts the canvases that
`void effect()` writes by index; set `tuaProbeCanvas` to draw one of them in
place of the first. `unset` lists variables that the shader reads before it sets
them, each with its `line`, `name` and `fix`. An input's `divides` names the
first `line` that divides by it and the components in `parts`; an empty `parts`
means all of them. Setting `tuaProbe` to `-2` draws the line of an array index
outside its array as `red + green * 256`, or 0. This works in `glsl3` shaders
and `desktop`. Each entry in `selectors` names a
node ID, the `index` to send as the `tuaProbe` uniform, its `type`, and
whether it sits in a `branch` or a `loop`. `tuaProbeChannel` (0 for all,
1–4 for one component), `tuaProbeSigned` and `tuaProbeRange` (orange above
1, blue below 0) change the painting without recompiling, and
`tuaProbe = -1` draws the unmodified shader unless one of them is set. `inputs`
lists the externs and uniforms a game sends, each with the `default` its
declaration gives it or `null`, and `refusals` explains
requested values that cannot be previewed. `hidden` lists `position()`
definitions without previews and why. Requested values inside helper
functions get selectors with a `helper` node ID: they are captured at a call
and shown by every `effect()` return. `sites` numbers each call from
`effect()` to a helper, then calls from `position()` to helpers only it runs,
and lists the `helpers` that run during it, the called one first; set
`tuaProbeSite` to one of them, or -1 for the first call. Each selector's
`stage` is `pixel`, or `vertex` for values in `position()` and the helpers only
it runs. Set `tuaProbeStage` to 1 to draw a `vertex` value, blended between
vertices, 2 to draw mesh lines, and 0 otherwise. The optional
`tune` list names up to eight float literal nodes to read from uniforms while
a user edits them. Each entry in `literals` gives the `node`, the uniform
`name` and the authored `value`; set every listed uniform before drawing.
Literals in either stage and in helpers can be tuned. Those that GLSL needs
as constants, and those inside macros, are omitted from `literals` and stay
unchanged. The probe never edits the
document and keeps the source's line numbers.

The `portable` action of `tua/shaderGraphEdit` writes out the whole-number
conversions desktop GLSL makes by itself, so the shader can also compile on
mobile and web. It returns a regular edit and `check`, the `pixel` and `vertex`
units of the result. Compile them to learn whether other problems remain.

The `initialize` action gives every variable in `unset` a starting value. It
needs no `node` and returns a regular edit.

To seed preview inputs, `tua/shaderGraph` with `sends: true` lists each
`Shader:send` or `Shader:sendColor` to this shader in game modules that load
it: the uniform `name`, its `value` when the argument is a plain number,
boolean or table of up to four numbers (otherwise `null`), whether it is a
`color` send, and the `site` as `file:line`. Values are read from the
source text, never evaluated, and the request only runs when asked.
Snapshot `controls` identify literal components and binding uses by node
index. The [Controls panel](../../features/shader-graph/editing.md#edit-values-and-expose-parameters)
groups runtime inputs, local defaults and textures. **Show uses** follows
resolved GLSL references to their exact source ranges, including separate
reads on the same line. The panel sends one literal edit at a time. It
checks the next snapshot against the expected source before sending a
queued component edit. For a binding
preview, `consumers` requests possible native Shader sends in up to 32
statically resolved loader modules. Dynamic or indirect consumers can be
missing. The `parameter` edit action checks literal types and binding safety
on the current version before proposing a change. Helper signatures include
port names, types, roles and explicit control defaults. The `subgraph` action
proposes extraction, instance creation, interface updates, custom definitions
and dependency cloning. Both extraction commands return `extractedRanges`,
mapping original node IDs to syntax kinds and UTF-16 ranges in the replacement.
VS Code uses these ranges to carry labels and descriptions into the helper
after the matching document snapshot arrives. For Detach, `detachedNodes`
pairs node indices in the original and proposed snapshots for each copied
helper and the caller. Tua checks the syntax tree structure after renaming
before returning these pairs. Interface and linked instance edits return
`mappedNodes` pairs in the same format. They omit added or removed control markers,
removed input qualifiers and newly inserted statements. For local or extern
renames and scalar or control value edits, `preserveSlots: true` indicates
that projected node indices stay the same. VS Code transfers notes only on
a complete snapshot matching the applied edit. Labels and descriptions stay in the layout.
Interface edits preserve arguments when a port
becomes a control. The optional `replaceInputs` list identifies zero-based
input indices whose literal arguments should take the new default.
The server checks the candidate graph again before returning
one versioned patch. Result handles resolve to existing GLSL locals. A versioned
`tua/shaderGraph` request with `fragment` set to a list of node IDs returns
portable typed operations, internal links and external inputs for copying.
VS Code adds saved custom labels and descriptions from the layout or drafts.
It validates these fields before adding any pasted cards to the graph.
A stage parameter stays in the shader. Its consumer can reference the
declaration ID and output channel through a proven local alias. VS Code stores
the stage and parameter slot in the clipboard and rebinds only a unique match.
The server proposes
versioned patches for typed draft chains, named output channels, explicit
bridges, disconnection, removing a selection, connecting a scalar draft to a float
literal, clearing the shader, palette insertion, subgraph extraction,
whole-shader presets, and wrapping one texture sample. With
`includeOperations`, the snapshot includes `templates`. Each template supplies
a typed draft operation, helper, stage and standalone source. Send its operation
ID as `preset` with `replacePreset`, `wrapPreset` or `insertStage`. The server recomputes
the patch from that recipe at the requested document version.
`resetPreset` changes literal tokens and the noise binding on one resolved
call. `presetImage` takes a texture port and a declaration ID in `from`.
The server checks the signature, original helper body, type and scope. VS Code applies each
patch to the open GLSL document. Cut, Delete and authored wire removal preview
the replacement first. A change to the selection or document invalidates the preview. See [the Shader Graph walkthrough](../../features/shader-graph/index.md#edit-a-shader-in-shader-graph).

## Shader uniform editing {#shader-uniform-editing}

For a local loaded with `shader "path.glsl"` or
`love.graphics.newShader("path.glsl")`, the first string argument of `:send`
and `:sendColor` offers uniform names with GLSL types and array lengths.
Unread uniforms rank last; `sendColor` prioritizes `vec3` and `vec4`.
Partial names and literal prefixes such as `"ripple" .. i` are supported.

Hover a name to see its declaration, shader location, expected Lua value, and
unread status. Pattern names list matching declarations. Go to Definition
opens the GLSL declaration; names declared in both stages offer both locations.
These features work in Luau and Lua without running LÖVE, and follow saved shader
changes and synchronized unsaved shader buffers. Unknown receivers and
macro-generated declarations stay unchecked. Proven uniform value mismatches report `TL2015`; see
[shader value checks](../../luau-and-lua/language/index.md).

For an optional uniform that may be optimized out on a target, use
`ShaderScan.safe_send(shader, name, ...)`. It checks `hasUniform` at runtime,
skips the send when absent, and warns once for that shader/name pair. Required
uniforms should use `:send` to retain static diagnostics and editor support.

## Shader compilation diagnostics {#shader-compilation-diagnostics}

In trusted workspaces, shader validation uses LÖVE with a headless
`glslangValidator` fallback in `auto` mode. Set `[shaders].validate` to `love`
or `glslang` to choose explicitly.

Validation starts after 500 ms of idle time and does not block completion or
hover. Unchanged inputs and validator identities are cached; replacing a
validator invalidates its results on the next run. Stale results are discarded.

`TL2016` appears on shader lines and loader calls. For compiler errors on
shader code, `data.shader` carries the producing validator, stage (when
known), target, normalized message and original compiler line in `raw`.
Open documents include `documentVersion`. This lets Shader Graph distinguish
a repeated error on a newer overlay from an expired result. Loader summaries
do not duplicate compiler lines. Open shader buffers are
validated before saving; saving, closing, changing references, or changing
`[shaders]` configuration refreshes the results. Missing LÖVE or validator
failures are reported in the language-server log. See [CLI shader checks](../cli.md#shader-compilation-checks)
for discovery, limits, targets, and platform requirements.

Other LSP clients must send `initializationOptions.workspaceTrusted = true` to
permit external validation, and synchronize shader text documents to validate
unsaved buffers. The VS Code extension supplies trust and shader synchronization
without claiming GLSL formatting or completion. Restricted Mode never starts
the validator.

## Optional shader editor setup {#optional-shader-editor-setup}

Open **Tua: Set Up Tua** and choose **Shader support (optional)** to associate
workspace shader files with **LÖVE Shader**. This keeps GLSL Lint from checking
LÖVE sources without their engine headers. The optional Shader languages
extension provides full GLSL highlighting. Restore removes only associations
owned by setup and preserves subsequent manual edits. Nothing is installed or
reconfigured automatically. Validation prefers LÖVE, then glslang.

The setup step’s **Check Shader Validators** button reports LÖVE’s version and
tests a built-in shader with each installed backend. It runs only on request in
a trusted workspace. **Select glslangValidator** saves a machine-scoped
`tua.shaders.glslangPath`; Restore Shader Associations also restores this
selection when it has not been changed manually. Changing this path or
`tua.love.command` restarts the server. LÖVE stays preferred.
