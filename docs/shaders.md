---
icon: lucide/package
---

# Shaders

Tua understands shader assets loaded by `shader "path.glsl"` and
`love.graphics.newShader("path.glsl")`. It can validate shader code, check
uniform names and values, and provide uniform completion, hover, and navigation
in the editor. See [shader uniform editing](lsp.md#shader-uniform-editing) and
[shader compilation diagnostics](lsp.md#shader-compilation-diagnostics).

`tua check` validates literal `love.graphics.newShader` calls in ordinary
`.lua` files as well as typed sources. It checks shader files and inline
sources from LuaJIT bodies, including modules with a paired declaration.

## Edit a shader in Shader Graph

In VS Code, put the cursor on a resolved shader path in a `.tua` or `.luau`
file and run **Tua: Open Shader Graph**. For a shader without a static reference,
open its `.glsl` file and use **Reopen Editor With… → Shader Graph**. Keep the
text editor open beside the graph to follow the same unsaved document in both
views.

Try the wave shader in the [feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/wave.glsl).
From `examples/features`, run `tua build` and then `love build --wave`.
The demo animates the player image. Save and rebuild to see ShaderScan
reload the changed GLSL. To compare rendered frames at two times and gains,
run `node editors/vscode/test/shader-wave-love.js` from the repository root
after building the unmodified example.

Click the `0.01` field on the number card and type `0.02`. Press Enter or
click away to apply the edit. Escape cancels the draft. Boolean inputs have
a true/false selector. If another view changes the shader first, the field
refreshes from the newer document.

To share a value, drag from the right port of `20.0` to the **B** port of
the **Multiply** card that uses `0.02`. Matching ports light up during the
drag. Tua introduces a local GLSL constant and connects both operands to it.
Change the constant on its card to update every connected use. Click **×**
beside an input to disconnect it and keep the current value. A disconnected
constant remains in the shader until you remove it. Undo reverses each step.

Wires connect matching types in simple statements in the same block.
An existing local constant must precede the destination. For shaders with
preprocessor directives other than the language pragma, use **Inspector**
to edit the source or copy a numeric literal once with **Reconnect Input**.
The same fallback is available for expressions that cannot safely be shared.

The toolbar counts the cards in the current graph. In
`examples/features/src/assets/subgraphs.glsl`, the **uv** card has **X**,
**Y** and a full **vec2** output. Follow **X** to **signalA** and **Y** to
**Cosine**. Both results feed **Vector 4** and then **Fragment Output**.
The assignments to `x` and `y` remain in the file.

Drag **X** to **Angle** to change `cos(y)` to `cos(uv.x)`. Undo, then choose
**Locals** on **uv** to show the named assignments. Drag **y** to the
**signalA** input to write `signalA(y)`. Undo restores `signalA(x)`.
The compact graph follows unchanged local values in the same block.
Writes, shadowed names and unresolved uses can keep the original cards visible.

Choose **Syntax** to inspect the complete source tree, including comments,
types and enclosing declarations. Switching views leaves GLSL unchanged.

The toolbar groups the node palette button (three nodes and a plus),
**Presets** and **Subgraphs** on the left.
Zoom and view controls sit on the right. In narrow splits, hover over an
icon for its action. The trash icon opens the **Clear shader** confirmation.

Select a node and open **Inspector** to see its source line and any validator
messages. The panel sits below the canvas in narrow splits. Collapse sections
you don't need. They stay folded as you select other nodes in that view.
Edit **Value** or **GLSL source** and click the checkmark to apply the edit.
Enter applies a number.
Ctrl+Enter or Cmd+Enter applies a source block. Escape or the reset button
discards the unapplied field edit. Use **Open Source** to jump to the selection
or **Preview Code** to pin its GLSL on the canvas. Both icons sit beside the
node name.

In **Connections**, click the link icon beside a port to open the same menu
as its canvas socket. **Layout** shows X and Y offsets from automatic placement.
Use the arrows to nudge a node or **Reset position** to clear both offsets.
These changes affect only the optional layout file.

For a draft, **Inputs** and **Outputs** show port names, types and link actions.
Edit a numeric default on the card or in the Inspector. For a vector,
enter one number per component separated by spaces or commas, such as
`0 0 1` for a Z axis. Press Enter or click away to apply. Escape cancels
the change. The draft stays outside the GLSL until you
connect it to a shader input.

Use the pointer and hand tools in the lower right to switch modes. With the
canvas focused, press **V** to box-select or **H** to pan. Hold Space to pan
temporarily. Shift-click or Ctrl/Cmd-click toggles a node. Shift+Arrow extends
keyboard selection, Ctrl/Cmd+A selects the visible graph and Escape clears it.
Drag selected nodes together or press Alt+Arrow to nudge the group. Authored
nodes need stable layout keys. Nudging them or dropping them on empty
canvas changes only the layout. Dropping onto a highlighted wire can edit GLSL.

### Edit values and expose parameters

Open **Inspector → Controls**. Expand **Runtime inputs**, **Local defaults**
or **Textures** to see the bindings in that group. Drag the divider or focus
it and use the arrow keys. Resizing keeps the canvas zoom, position and
pinned Code Preview.

Search by name, type, value or line. Try `offset vec2` or `L8`. Search
includes collapsed groups and opens matches temporarily. Clear the search
to restore the previous groups. Each group lists 100 matches at a time.
Choose **Show more** to see the next page.

Use the line button to open a declaration or value. **Show card** centers
a runtime binding. **Show 2 uses** on `gain` lists both resolved GLSL reads
with highlighted snippets. Pick a line and column to select that exact use,
even when both reads share one line. Returning to Controls keeps the search
and scroll position. The count covers resolved shader references only.
Game-side sends appear separately in binding previews.

Try [controls.glsl](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/controls.glsl).
Change X in the offset and press Tab to edit Y. You can keep typing as the
graph refreshes. Controls apply changes in order and stop if the source
changes unexpectedly. Pick a tint. If you pick again while the first
edit is pending, the last choice sets the final RGB color. Unchanged channels
keep their original precision. Use W for alpha and the numeric fields for HDR.
A float mask switches between `0.0` and `1.0`. A GLSL `bool` uses true and false.
Recognized preset calls offer reset values from the recipe and enforce any
declared range and step. In a preset field on a card, use Home to restore
the default and Enter to apply it. On a Vec3 or Vec4 draft, pick RGB before
connecting the result. Custom helpers keep their authored arguments.

Choose **Expose as extern** on the shared `gain` value. Name it `amount`
and review both uses. Apply the patch and send `shader:send("amount", 0.125)`
before drawing. An extern has no initialized value from the original literal.
**+ Parameter** can also declare an unused input. Wire its card to a
compatible socket. For time or resolution, send the clock or dimensions
from the game. The snippets are examples and never execute in the editor.

**Rename** and **Demote** preview the GLSL changes and warn about game calls.
Demotion needs explicit replacement values. Review dynamic and indirect
sends separately and change game code yourself. Tua leaves ambiguous names,
conditional declarations and unsupported types available as source.

For a two-image example, open
[shader_controls.tua](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/shader_controls.tua).
**Choose sprite** shows the draw call. **Choose image** or **Choose noise**
on an Image binding shows how to send an existing project texture.
**Sample at UV** creates a wired Sample Texture draft. No image files
are generated, uploaded or stored in layout metadata.

### Copy a wired selection

Select typed operations or drafts. Use the **…** menu beside the hand or
press Ctrl/Cmd+C, then Ctrl/Cmd+V to paste near the center of the canvas.
Ctrl/Cmd+D duplicates the group with a small offset. Both actions make drafts.
Each draft keeps its own copy of the saved custom label and description.
Edit either field in the Inspector without changing the original. Copy and
Cut include those details as plain text in the clipboard fragment. Duplicate
leaves the clipboard alone. GLSL result names stay with the original.
Stage parameters stay shared. For example, duplicate **UV** and **Cosine**
in `subgraphs.glsl` to create a Cosine draft wired to **UV.Y**. Copying
Cosine alone keeps that same channel. Paste asks for a replacement if the
destination lacks a unique compatible stage input.
The clipboard accepts up to 64 cards in a versioned Tua fragment. For source
blocks without a matching operation, use **Code Preview** to copy GLSL.

Try [selection.glsl](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/selection.glsl)
from the features example. In the helper, select **Cosine** and Shift-click
**Sine**. Copy them, switch to **effect** and paste. The internal wire survives.
The helper parameter is out of scope. Connect **time** to the new Sine's
**Angle** input, then connect Cosine to the **B** input holding `0.01`.
Only that last connection writes GLSL. An unambiguous matching uniform can
rebind by name and type. For a missing input, connect a replacement or
disconnect it to accept the default. Tua checks scope again at connection time.

### Remove nodes and wires

Select a node, a group or a wire and press Delete or Backspace. You can also
focus an input socket and press Delete. A draft disappears immediately and
its downstream draft inputs return to their saved values or defaults. Draft
changes have no document undo history.

For GLSL, check the affected lines and proposed replacement before confirming.
Disconnecting a shared scalar keeps its value. Other supported expressions
use a typed fallback, such as `0.0` for a float. Unused simple locals can be
removed. Delete and Cut keep locals that call custom helpers, even when
the return value is unused. The call may write an output or discard the
pixel. Tua refuses unsafe edits, including deleting the stage output,
dropping side effects and leaving a declaration's references unresolved.
Use the source editor for those changes.

Ctrl/Cmd+X cuts a copyable selection. Canceling the preview leaves the
clipboard and shader unchanged. Confirming applies one document edit. Undo
restores GLSL, including the copied chain in the example above.

### Preview rendered values

The **Pixel Color** card shows a small rendered preview of the finished
shader above it. Hover any pixel-stage card and choose the eye button to
preview that card's value the same way: floats are gray, `vec2` values fill
red and green, `vec3` values fill RGB, and `vec4` values draw over a
checkerboard so alpha is visible. NaN and infinite values paint magenta.
A value inside an `if` block appears only where that branch runs, and a
value inside a loop shows its first iteration. In a shader without a vertex
stage, values inside helper functions preview too: by default each pixel
shows the helper's first call, and the Preview tab's **Call site** picks one
call in `effect()` instead. **Selection actions** offers
**Show previews** and **Hide previews** for the selected cards, and **Show
all previews** and **Hide all previews** for every card in the view.

Previews compile the same GLES program LÖVE 11.5 builds on mobile and the
web, draw it with WebGL on a white square sprite, and leave GLSL, undo and
the saved file unchanged. Which cards show a preview is stored in the
optional `.tuashader` layout file. Values that the game sends, such as
`time`, start at zero. A preview is a design aid rather than the running
game: check the result in stock LÖVE before you ship it.

To tune a value, drag its number sideways on the card, in **Controls** or in
a preset's controls. Open previews follow the drag, and releasing writes one
undoable GLSL edit. Hold Shift to move faster or Alt to move slower, and press
Escape to cancel. Typing in a number field previews the value too, before
you press Enter. Previews wait for the edit when GLSL needs the number as a
constant (a `const` initializer or a loop header), in vertex code, and in
helpers of a shader with a vertex stage.

The **Preview** tab beside **Inspector** and **Controls** shows a larger
preview of the selected card, or of **Pixel Color** when nothing
previewable is selected. Choose **Pin**, or Ctrl/Cmd+Shift-click a card,
to keep one value in view while you select others. **Show card** selects
and centers the previewed card. **Save image…** writes the preview as a PNG
with the exact pixels a LÖVE Canvas would hold, which is useful for docs and
bug reports. The tab also changes how the preview is
drawn, without editing GLSL:

- **Scene**: the sprite (a built-in shape, or **Custom asset…** for any
  project image), background (checkerboard, dark, light or
  transparent, which shows exactly what a Canvas would hold), tint
  (`love.graphics.setColor`), blend mode, filter and whether the target is
  the screen or a Canvas.
- **Display**: one channel as gray, **Signed** to map −1…1 to 0…1, **Range
  check** to paint components above 1 orange and below 0 blue, and **Zoom**
  to magnify pixels 2× or 4×.
- **Time**: play, pause and speed for a `time` value.
- **Defines**: check the macros your shader tests with `#ifdef` to preview
  those blocks. Previews always define `TUA_PREVIEW` and the game never
  does, so `#ifdef TUA_PREVIEW` can supply a stand-in for a value only the
  game provides. Defines never change the GLSL file.
- **Updates**: turn off **Live update** for very large shaders. Previews
  then keep the last result, marked out of date, until **Refresh now**.
- **Runtime inputs**: values for each `extern` or `uniform`, as a game would
  send them with `shader:send`. Color inputs (sent with `sendColor` or named
  like `tint` or `color`) also get a color swatch. A value starts from a literal
  `shader:send` in your game code when there is one, and each input says
  where its value came from. Changed values are kept in named test sets:
  choose **New** or **Duplicate**, rename a set, and switch between sets.
  Each `Image` input can use a project image instead of white, LÖVE's
  default for an unsent image; a missing file says so and falls back to
  white. **Copy as Lua** copies the current values as `shader:send` calls,
  loading chosen images with `love.graphics.newImage`. Test
  sets are saved in the `.tuashader` layout file, never in GLSL or a
  package.

### Find a node in the graph

With the graph focused, press **Cmd+F** on macOS or **Ctrl+F** on Windows
and Linux, or click the magnifying glass next to **Fit**. Search the cards
in the current view by operation, result name, parameter, display label,
description or GLSL expression.
This includes drafts and offscreen cards. The palette (**Shift+A**) is for
adding nodes. Switch back to **All GLSL** to leave a focused subgraph.

Try `Wave` in `examples/features/src/assets/astronaut.glsl`. The results list
shows **Wave · sky** and **Wave · reflection** with their function and line.
Type `p` to jump straight to the subtraction. Exact names and expressions
take priority over partial matches. A folded UV local such as `float y = uv.y`
leads to the UV card and its original declaration.

| Action | Shortcut |
| --- | --- |
| Preview the next or previous match | Enter or Shift+Enter, or the down and up arrows |
| Select the previewed card | Click its row or press Cmd/Ctrl+Enter |
| Open the exact GLSL range | **Source** or Alt/Option+Enter |
| Return to the previous view | Escape or the close button |

Matches refresh as you edit the unsaved shader. Drafts have no source range
until connected. Browsing results leaves the other split, node positions and
undo history alone.

### Navigate the graph

The canvas follows your VS Code color theme. Switching themes keeps your
selection, zoom and pan position.

Scroll to zoom or choose **Fit** to see the full graph. At low zoom the
overview simplifies cards while keeping the wires and sockets visible.
Select a node and choose **Focus selection** to center it at 100% for editing.
If the canvas is narrower than 300 pixels, focusing or placing a draft also
closes the docked palette. Reopen it with Shift+A.
Drag a node to rearrange it when shared layout is available. Double-click a
node or choose **Open Source** to reveal its GLSL range.
From the text editor, run **Tua: Open Shader Graph** to reveal the node at the
cursor. In the compact graph, Left follows the input wire and Right follows
the output wire. At a fork, step to a wire with `[` or `]` to choose a branch.
Up and Down move through the card list. VS Code undo and
redo work on both text and graph edits.

The graph shows source order, expression inputs, and authored preprocessor
branches. Use the source field on a node to edit declarations, control flow,
or source that cannot be safely reconnected. Missing syntax can leave part of
the graph visible while you repair the shader. Compiler diagnostics are shown
on the affected node when a shader validator is configured.

Try changing `Texel` to `invalidPixel` in the wave example. Select the marked
call to see which validator, shader stage and targets reported the error.
**Inspector → Diagnostics → Copy raw errors** copies the original compiler
lines for that card. **Code Preview → Copy GLSL** still copies the complete
document. Restore `Texel` to clear the error. Validation runs after an idle
pause in a trusted workspace.

**Draft · Repair input** means a pasted input is missing or its source
changed. Open the draft in the Inspector to identify the input, then reconnect
it or disconnect it to restore its default. Draft warnings stay out of
the shader and the Problems panel.

Select an eligible macro invocation and choose **Check Inline Macro**. Inspect
the original invocation and the replacement, then choose **Inline** to apply
one undoable edit. Tua requires equivalent preprocessed tokens across LÖVE
stages and targets. When it cannot establish equivalence, the graph shows why.

### Label and describe a node

Select a card, open **Inspector → Node details**, then enter a **Display
label** or **Description** and choose **Save details**. Try naming the
astronaut shader’s subtraction `Sprite offset`. Its result stays `p` in
GLSL. The original operation remains visible in the Inspector and searchable
in the graph. Click the speech bubble on a card to open its description.
Clear a field and save to remove it. Escape cancels unsaved changes.

Labels and descriptions are plain text shared by graph views. They do not
edit the shader or add GLSL comments. Save details on a draft before wiring
it into the shader. Each card in the connected branch keeps its own label and
description. A labeled constant stays visible even where an unlabeled value
would normally appear inside another node. When a split and its input become
one expression, their details share the resulting card.

Renaming a local result or extern through the graph preserves notes on the
binding and on expressions that use it. Editing a scalar or control value
also keeps the notes, even when the value changes sign.

Canceling a connection preview keeps the draft and its details. Discarding an
unconnected draft removes its details. **Session only** indicates an open graph
without writable project layout. Structural edits to GLSL can leave saved
details unmatched.

Node positions, collapsed groups, labels and descriptions can be shared in
`shader-graphs/<source-relative-path>.tuashader`. VS Code remembers pan and zoom
for each shader and editor column in the workspace. Reopen two splits in
the same columns to restore their separate views. A missing or invalid
layout file uses automatic placement. Game builds and packages use the saved GLSL and exclude graph
layout files.

### Organize the canvas

Shift-click cards or press **V** and drag a selection box. Open **… →
Arrange selection** to put producers before consumers. **Align left** and
**Align top** line up cards. For three or more cards, use **Space horizontally**
or **Space vertically** for equal gaps. The group moves past fixed cards
when needed. If the layout cannot fit, try a smaller selection. Connected
cards use project layout and drafts keep their positions for this session.

Choose **… → Add labeled frame** for a selection. Drag the title to move
the members together and the lower-right grip to grow or shrink the frame
around them. Both controls also accept arrow keys. The pencil renames it.
The × removes just the frame. Membership stays fixed as cards move. Frames
containing drafts last only in that view while the drafts exist.

Double-click a wire to add a **bend** at that point. Drag the dot, or focus
it and use the arrow keys (**Shift** for larger steps). Double-click the
dot or press **Delete** on it to remove just the bend. With a wire selected
or a single connection traced using **[** or **]**, press **B** to toggle
a midpoint bend. Both segments accept Code Preview and compatible insertions
at the original input. A bend needs unique source and input keys.

For a long connection, select the wire or step to it and press **R**
(**… → Fold wire**). Give it a name. Click either endpoint to jump to
the other card. The endpoint’s **…** lists the producer and each use
of that output. It also lets you rename the pair or **Show continuous wire**.
Restoring a wire brings back its bend. Two wires can share a label. Tua
follows the projected ports, even across functions with identical labels.

### Edit guarded stages

A top-level `#ifdef VERTEX` around `position` or `#ifdef PIXEL` around
`effect` exposes the same typed calculations as an unguarded entry.
Open **Syntax** to see the original directives. Nested configurations,
alternate branches and mismatched guards stay available as source blocks.

When both stages have typed sockets, the canvas groups them into **Vertex**
and **Pixel** regions. Follow **Vertex Position** and **Pixel Color** to
the outputs. Choose **Focus** on a region to work inside one function, then
**Both stages** to return. The arrow on a heading folds that stage in this
view. These actions leave the document and saved layout alone.

### Inspect varyings

Open **Controls → Varyings** to see which values cross from the vertex
shader to the pixel shader. Click a line number to select the declaration,
write or read in GLSL. To go back, put the caret on that name and run
**Tua: Open Shader Graph**. Both directions follow unsaved changes.

The list includes referenced LÖVE values such as `VaryingColor`. Check
conditional declarations against the active branch. **Other references**
includes uses in helpers whose stage cannot be established unambiguously.

### Pass a vertex value to the pixel shader

Open [stage-link.glsl](../examples/features/src/assets/stage-link.glsl).
Drag the `vec2` output of `gradient` in Vertex onto the `uv` input of `band`
in Pixel. Review the proposed `meshUV` connection. **Edit connection** lets
you change its name or endpoints. Cancel leaves the document untouched.
A dashed wire shows the interpolated value by name. Tua derives that wire
from the GLSL when it can trace one direct write to the visible reads.
Ambiguous assignments and pinned details stay as separate nodes.

You can also choose **Controls → Varyings → Pass value…**. Pick `gradient`, name
the varying `meshUV` and select `band = uv` as the pixel input. **Preview**
shows the shared declaration, the assignment before the vertex return
and the exact pixel read to replace. **Apply to GLSL** makes one unsaved
edit. Undo once to remove all three changes. Editing the text invalidates
an open preview.

LÖVE interpolates the vertex result over each triangle. The calculation
stays in `position`. The picker offers initialized `float`, `vec2`, `vec3`
and `vec4` locals, explicit vector channels (`x`, `y`, `z`, `r`, `g`, `b`,
`a`, `rgb`), and the position parameter's whole value and components. You can
also drag a component such as X or Y from a `vec2` local to a scalar input
such as `blue`. A later write to the local can change its value before the
vertex return, so Tua excludes it. Pixel inputs include matching literals,
names, simple swizzles, and numeric vector constructors (`vec2`, `vec3`,
`vec4`). Implicit casts and reversed Pixel → Vertex links are refused.

Select a dashed stage wire, or choose **Select wire** on its varying in
**Controls → Varyings**, to inspect its type, vertex write, and pixel uses
in the Inspector. Folding a stage keeps the wire in the Inspector. **Follow**
jumps to the producer or consumer even when its stage is folded (unfolding
that stage automatically). From the Inspector or **Controls → Varyings**,
preview a **Rename**, a **Change producer**, or **Replace…** on a single
pixel read while keeping other reads intact. A replacement must be a float
literal, a `vec2`/`vec3`/`vec4` constructor, or a name visible at that read,
optionally swizzled, with exactly the varying's type.
When passing a vertex value that already has an equivalent varying, **Pass
value…** offers to **Reuse existing** for the second consumer (refusing
shadowed destinations). **Remove…** stays disabled until zero pixel reads
remain, then asks for confirmation before deleting the unused write and
declaration. Hand-written or conditional varyings remain read-only for GLSL
editing. A direct write of the position parameter or one of its offered
components, such as `meshUV = pos.xy;`, is a traceable producer as well.

Every stage edit can be made from the keyboard. Press Enter on a vertex
output handle and choose **Mark output**, then press Space on a pixel input.
The review opens the side panel when it is closed and keeps focus on its
**Apply** button.

On a pixel-only shader (unguarded or inside `#ifdef PIXEL`), choose
**Controls → Varyings → Add vertex stage…** (or click `vertexOutput` in the
palette) to preview inserting a standard `position()` entry before editing
it. With a stage wire selected, **Code Preview** shows the vertex expression,
shared declaration, and receiving pixel read labeled as interpolated (not
recomputed per pixel), along with any validator diagnostics and line links.

The shader
needs a standard `position` with one straight-line path to a final return
and a four-argument `effect`. Either entry can be enclosed in its own
`#ifdef VERTEX` or `#ifdef PIXEL` guard. Use GLSL for other control flow,
preprocessor configurations and types.

### Rewire an operation

Select a calculation and open **Inspector → Rewire**. Choose a replacement,
review how each input and output maps, then click **Replace operation**.
For example, replace Sine on a shared local with Cosine. Only the function
name changes. The angle, comments, consumers and saved position stay in
place. Drafts also keep their wires and values, including defaults hidden
under a connection. Choices require matching typed ports and preserve
operator precedence. If Tua cannot prove the edit, use GLSL source.

Use **Swap inputs** in the same section to exchange both operands in
one edit. Subtract changes from `a - b` to `b - a`. Draft wires and their
fallback values move together. Calls with unknown effects, assignments
and increments stay in source.

To move several wires, click a named output and choose **Transfer
consumers** or use **Inspector → Rewire**. Choose the new output, review
the destination names and lines, then uncheck any inputs to leave alone.
For example, try this inside a pixel function with a `vec2 uv` parameter.

```glsl
float a = sin(uv.x);
float b = cos(uv.y);
float c = a - b;
return vec4(a, a, c, 1.0);
```

On Sine, choose Cosine as the new output and leave Subtract unchecked.
Only the first two arguments to `vec4` become `b`. One Undo restores both.
Choose `c` with Subtract still checked to see why that would create a cycle.
Tua checks each selected input before making any change. Transfer works
on direct, proven reads from locals, shader parameters and externs. In a
draft chain, **Transfer draft consumers** keeps the whole change in the
graph. Move draft and source connections separately. Each action accepts
up to 64 inputs.

### Rename a GLSL variable

For a named local such as `p`, use **Inspector → GLSL variable**. Enter
`relativeUV` and click **Rename** or press Enter. Tua updates the declaration
and its resolved reads together in the open shader. Undo restores them in
one step. Escape resets an unsubmitted name. On a numeric draft, use
**Draft result → Set name** to choose the name before connecting it.

On a supported extern, choose **Rename binding…**, enter the new name and
preview the changes. Review the game-side references before applying. Update
any `Shader:send` or `sendColor` calls in your game separately. A name can
be unavailable or rejected when references are shadowed, ambiguous or
unsupported. You can still use a display label without renaming the variable.

### Built-in operations and extern inputs

In the compact view, **Sine** and **Cosine** each have an **Angle** input.
**Mix** has **A**, **B**, and **Factor**. **Texel** takes an image and UV
coordinates and returns a color. A number passed directly to a built-in
is editable on that port. A connected expression keeps its wire.

Try replacing `sin(uv.y * 20.0 + time)` in the wave example with
`mix(sin(0.5), cos(time), 0.3)`. Change the angle on **Sine**, then drag the
output of **Extern · time** onto **Angle**. Both operations now read from
one `extern number time;` declaration. The card shows the declared type.
The game still supplies the runtime value.

A float or number uniform can replace a compatible float literal when it is
in scope. An operation such as `sin(0.5)` can share its result through a
local constant when all its arguments are float literals. Tua keeps calls
that depend on runtime values in place. Use **Syntax** to inspect the source
tree, including declaration details and individual arguments.

### Use the parameters declared in your shader

Press **Shift+A** and expand **Shader Parameters** under **All** or **Nodes**.
The names and types follow your unsaved GLSL. Drag a row to empty canvas or
search by name, type or `extern` and press **Enter**. Placing an input moves
its existing card or reveals an unused input. It keeps the declaration and
its wires intact. In a project, positions use the optional layout file.
Loose shaders keep placements while the document is open.

To connect in one gesture, drag a row onto a highlighted input socket or
its label. Try this in `examples/features/src/assets/wave.glsl` by dropping
`screen_coords` on **Texel → UV**. Only that argument changes. Undo once
to restore `uv`. A vector supplies its full value to a matching vector input.
For a float input, choose a channel such as **X** or **Y**. Press **Escape**
to cancel the choice.

You can also drop **Sample Texture** straight onto **Fragment Output → Color**.
It uses the shader's image and texture coordinates. Drop **Sine** on a float
input to wrap its current GLSL value in `sin(…)`. Constants and LÖVE inputs
replace the selected value. Incompatible drops leave the shader unchanged.

To build a chain first, drop **Sample Texture** on empty canvas. Drop
`texture` and `texture_coords` directly onto its **Texture** and **UV**
inputs. The draft shows both wires without editing GLSL. Connect **RGBA**
to **Fragment Output → Color** to apply the chain in one undo step.

The full graph lists typed `effect` and `position` inputs and global bindings.
Focus a helper in **Subgraphs** to see its own inputs and available globals.
Ambiguous bindings and inputs that cannot be wired safely may be absent.
Use **Syntax** to inspect their declarations. **LÖVE Inputs** remains
available for engine values and operations such as **Texture Color**.

### Use LÖVE inputs

Press **Shift+A** and search for **LÖVE Inputs**. Drag a card onto the
canvas and connect its output to a compatible socket. Search by purpose
(`resolution`, `UV`), stage (`pixel`, `vertex`) or GLSL name (`love_ScreenSize`,
`TransformMatrix`). LÖVE supplies these values at draw time.

- **Screen Size** gives you **Width** and **Height** in pixels, **Size**
  as a `vec2`, and **Raw** as the full `love_ScreenSize` vector. In
  `examples/features/src/assets/love-inputs.glsl`, dividing screen coordinates
  by **Size** maps them to the current render target's width and height.
- **Transform Matrix**, **Projection Matrix**, **Transform Projection** and
  **Normal Matrix** are available in both stages. Use **Mat3 × Vec3** for
  the normal matrix.
- In `effect`, use **Sprite Image**, **Texture Coords**, **Screen Coords**
  or **Tinted Color**. **Texture Color** samples the image at the texture
  coordinates. Tua follows the parameter names in your shader.
- In `position`, **Position Matrix** is the combined matrix parameter.
  **Vertex Position**, **Vertex TexCoord**, **Vertex Color** and
  **Constant Color** expose vertex inputs.

For game values such as elapsed time, declare an `extern number time;`
and update it with `shader:send("time", love.timer.getTime())`.

### Trace a connection

Select one card to highlight its paths through the current graph. **Dashed**
wires lead into the card and **solid** wires lead out. Thinner wires belong
to other branches. Each wire keeps its value color.

When the card has several connections, use the arrows beside the wire count
or press `[` and `]` on the canvas to follow one at a time. The label names
both ends of the wire. Press **Escape** or close the label to see all the
paths again. Stepping keeps the selection, zoom and node positions in place.

Press **I** or click **Isolate branch** (the eye) to hide unrelated cards
and wires in this split. For example, select UV and step to one use of X
before isolating. **Show all** counts hidden cards, wires and any hidden
diagnostics. Explore the path or zoom in, then choose **Show all**, **I**
or **Escape** to restore the original selection, stepped wire and camera.
Changing the shader, switching scope or opening Find exits isolation.

Press **F** or click **Frame selected branch** beside the pan and select
tools to fit the highlighted cards in the canvas. Step to one wire first
to frame only that path. After clicking **Frame**, use `[` and `]` to keep
stepping or **Escape** to show all paths without moving focus back to the
canvas. You can also click a wire and press **F** to
follow it in both directions. With several cards selected, **F** fits
just those cards. **Fit** still shows the whole graph.

Choose **Restore view** or press **Shift+F** to return to the zoom and
position you had before framing. You can frame several paths before
returning. Framing leaves the selection, node layout and GLSL unchanged.

Try selecting **uv** in `examples/features/src/assets/subgraphs.glsl`. Step
between **X** feeding `signalA` and **Y** feeding **Cosine**. Select **Cosine**
to follow its result toward the pixel output.

### Connect typed sockets

For a distant connection, click an output or focus it and press Enter.
Choose **Mark output**, pan or use **Find in Graph**, then click a compatible
input or press Space on it. The badge shows the pending connection. Click
it or press Escape to cancel. Changing function scope, editing the source
or losing the endpoint cancels the mark too. Direct dragging still works.

Follow the color of a value from its card to the matching input. Scalar
numbers are amber, `vec2` is green, `vec3` is blue and `vec4` is purple.
Each socket and wire uses the type it carries. For example, **UV** has a
green vector output and amber **X** and **Y** outputs. Hover a socket or
open **Inspector** to read its exact type. Matching colors alone do not
guarantee a connection. Tua also checks the stage and scope.

Drag an **output** to empty canvas to start a new branch. The picker opens
where you release the wire and lists compatible nodes and their inputs.
Search by name, use the arrow keys and press **Enter** to connect. If several
inputs match, pick the one you want, such as **Subtract → B**. Press **Escape**
to cancel without placing a card.

Try it in `examples/features/src/assets/subgraphs.glsl`. Drag **uv → X** to
empty canvas, type `sine` and press **Enter**. The new **Sine** draft receives
`uv.x` on **Angle**. You can keep building from its output without editing
GLSL. Connect that output to **Cosine → Angle** to change `cos(y)` to
`cos(sin(uv.x))`. Undo once to restore the shader.

Click a socket or focus it and press **Enter** for a searchable list of
connections. The initial list shows one compatible input per operation.
Search for `subtract` or `divide` to reveal **A** and **B**. Use **Down**
to highlight the operand and **Enter** to attach the wire there.
Each socket identifies its direction, type and name. The palette
offers scalar math, vector constructors and arithmetic, channel operations,
texture sampling and vertex transforms. A boolean cannot feed a float mask.
**Fragment Output** and **Vertex Output** locate existing stage returns.
Use a shader with a standard LÖVE `effect` or `position` signature for stage
inputs. Tua uses the actual parameter names in that function.

**Remap** accepts increasing and decreasing ranges. Mapping 0.75 from
1 → 0 into 0 → 1 gives 0.25. Equal input bounds return **Out Min**.
Values outside the input range extrapolate. Use **Clamp** to limit them.

1. Open the wave shader, press **Shift+A** and drag **Texture Coords** onto
   blank canvas. Click its **UV** output and choose **Add · Split Vec2**.
2. From **X**, add **Combine2**. Drag **Y** to **Y** on Combine2. This
   disconnected chain lives in both graph splits without changing the file.
3. Connect **XY** to **UV** on **Texel**. Tua writes the reachable chain in
   one undo step. A scoped local holds the split input. Each channel keeps
   its own handle when you reopen the file. This example samples the original
   coordinates, bypassing the wave offset. Undo to restore the wave.

You can also start at the receiving node. In `subgraphs.glsl`, expand
**Locals** on **uv**, select **y** and open **Inspector → Connections**. Click the
link beside **In**, search for **Split Vec2**, then choose **Add · Split Vec2
· X**. This places a draft. Drag **X** to **In** to write the connection.
The Inspector shows **Split Vec2 · X → In**. Drag **Y** to the same socket
to switch channels. The draft starts with `vec2(0.0)`. Connect a vector to
**XY** to supply coordinates. In **Syntax**, you can see the local variable
that stores the vector.

The socket menu offers explicit recipes where types permit them. Try **Scale**
from a float to UV, **Combine** to construct a larger vector, or **Sample at
UV** from an Image to a color. **Mix 50%**, **Multiply blend** and **Alpha
over** combine the new value with the existing input. Review the proposed GLSL
before accepting. Cancel leaves the source and drafts intact.

Disconnect a draft wire to restore its previous field. For authored inputs,
reset to zero, false or the identity matrix, or choose a replacement for an
Image. The sprite fallback uses the pixel function's Image parameter. After
a text edit, reconnect any draft links marked **Stale**. Tua checks up to
64 reachable operations and 24 levels per edit. Use source for ambiguous
bindings, conditional evaluation or expressions with side effects.

### Start from a preset or apply one to a sample

Choose **Presets** to browse 36 LÖVE templates. Search by name, category,
or control. Try **Wave**, **Outline**, **Hit Flash**, **Water Shimmer**,
**Voronoi Energy**, or the five **SDF** shapes. Inspect the GLSL before
applying it. Opening the picker and changing the selection leave the file
untouched. Editing the shader in another view closes the preview.

- **Place draft** puts a pixel preset on the canvas without writing GLSL.
  Edit its defaults and wire its output to a compatible input, such as
  **Fragment Output**. This writes the connected draft in one edit. You
  can also drop a diamond-marked effect from the palette on empty canvas.
- **Apply to Texel** wraps the selected two-input sample, preserving its
  image and UV arguments. Try **Posterize** on the wave example. Dropping
  the effect directly on the Texel card does the same thing. Open the
  resulting call to see the operations inside. An identical earlier
  definition can serve several calls with different values.
- **Replace shader** writes the entire preview in one undoable edit. If
  the document has unsaved edits, confirm the replacement or cancel it.
  The Wave template displaces both axes. Try Strength 0.025, Frequency 28
  and Speed 1.6. Frequency also multiplies elapsed time.
- **Vertex Wave** needs a subdivided mesh. Choose **Preview vertex insertion**
  to inspect the code to append to an existing pixel shader, then **Insert
  vertex stage**. A second position stage is refused. Replacing the whole
  file instead gives you the vertex wave and a pass-through pixel stage.

Insertion needs a complete shader without conditional directives. Conflicting
helper names and shadowed bindings are rejected. Preset arguments and helper
bodies are ordinary GLSL. Opening an existing shader leaves its bytes alone,
even if its original template has changed.

Try `tua build` and `love build --presets` from `examples/features`.
Open `src/assets/preset-layers.glsl` and change the Wave strength on
the reflection from 0.006 to 0.018. Rebuild to compare the waves above
and below the waterline.

Select a preset call and open **Inspector → Preset controls** to change
numbers, vectors and colors for that call. **Sprite** and **Noise texture**
list compatible image inputs. Choose a different image for one instance
without changing other calls. **Reset instance** restores literal values and
the default noise binding in a single undo step. It keeps the sprite, UV,
time and connected expressions. Use **Open ↗** to edit the shared helper.
After customizing its body, edit the call arguments directly.

Send elapsed seconds to animated shaders. Quaternion UV Rotate, Symmetry
Kaleidoscope and Truchet Tiles use `time`. Checker Flash and Voronoi Energy
are static. Check `shader:hasUniform("time")` when switching presets.

**Texture Noise Water** requires a separate noise image. Set `noiseWidth`
and `spriteWidth` on the call to the corresponding image widths in pixels
(defaults 64 and 65). Bind the image once after loading or reloading the
shader. Update time before drawing.

```lua
shader:send("noiseTexture", noiseImage)
shader:send("time", love.timer.getTime())
```

### Place a draft and preview its GLSL

Press **Shift+A** and drag a node such as **Sine**, **Cosine** or **Float Constant** onto
empty canvas. The **+** beside each item places it at the center. You can also
right-click empty canvas and search for a node. In an empty shader, choose
**Start fragment** for a pass-through effect, or start from a preset.

In the wave shader, drop **Sine**, type `0.5` into **Angle** and press Enter.
Drag the draft’s right port to **B** on the **Multiply** card that uses
`0.01`. The expression now ends in `* sin(0.5)`. Undo restores the original
literal. A draft can replace a matching input in a supported simple statement.
Dropping directly on an eligible card wraps its existing value instead.

Drafts are shared across graph splits. They stay out of GLSL and layout files
until you connect them. **Discard draft** removes one. Closing the document
discards all unconnected drafts. **Clear** asks before removing the shader
source and can be undone in VS Code.

### Build and reuse a named vector

Try the animated astronaut with `tua build` and `love build --astronaut` from
`examples/features`. The entire shader in `src/assets/astronaut.glsl`
was built with palette cards, fields and wires. To recreate its central branch
in a blank `.glsl` file, choose **Start fragment** and press **Shift+A**.

1. Place **Texture Coords** and **Subtract Vec2**. Connect the full UV vector
   to **A**. Set **B** to `0.5 0.39`. Enter `p` in **Name result…** and press Enter.
2. Send the whole result to **Length Vec2** to measure the distance from the sun.
   Send **X** and **Y** to separate **Abs** operations. Feed those into
   **Max** for the distance from the center of the square sprite crop.
   You can use the same output on several wires.
3. For a quick grayscale check, send **Length Vec2** to all three components of
   **Combine3**, then use **RGB + Alpha** with alpha `1`. Connect its
   result to **Fragment Output**. Only drafts that feed the output enter GLSL.
4. Reopen the graph. The subtraction still owns `p`, `p.x` and `p.y`. Change the
   result name on that card to rename its resolved reads together. Undo
   restores the previous name. A name has to be unique and valid in GLSL.
   When a write or shadow makes a link ambiguous, inspect the source in **Syntax**.

For the complete scene, open `src/assets/astronaut.glsl`. **Controls → + Parameter → Time**
adds the animated input in a new shader. Two **Wave** calls share a helper
and have independent strengths. Follow their **RGB** and **A** outputs into
the sky and reflection blends. **Lerp Vec3** mixes colors and **RGB + Alpha**
assembles the final color. Single vector outputs offer component sockets.
Operations with several named outputs keep their own ports. Connect a vector
to a matching **Split** operation when you need individual components there.

### Insert a node on a wire

Open `examples/features/src/assets/subgraphs.glsl` and press **Shift+A**.
Drag **Sine** onto the wire from **uv → Y** to **Cosine → Angle**. Look for
**Insert Sine → Cosine · Angle** before you release. The label follows the
highlighted wire and shows its type and destination. **GLSL** marks a source
edit, **Draft** changes a draft connection, and **Inspect only** attaches
Code Preview. If the pointer lands on a different wire at release, the
graph cancels the insertion.

Release on the highlighted wire. The graph connects both sides and the unsaved
GLSL changes from `cos(y)` to `cos(sin(y))`. Other uses of `y` stay as
they were. Use **Undo** once to restore the direct connection.

To move the **Sine** you just inserted, drag its title onto the wire from
**uv → X** to **signalA**. When that wire highlights, release. The two
expressions become `signalA(sin(x))` and `cos(y)`. One **Undo** restores
both branches. Dropping away from a highlighted wire only moves the card.

To reposition a canvas card over a wire, hold **Alt** (**Option** on macOS)
through the drop. **Move only** replaces the insertion label and the wire
highlight disappears. Release the key before dropping to restore the
insertion preview. This also works for drafts and Code Preview. If layout
storage is unavailable for an authored card, it returns to its old position
with its connections intact.

Press **Escape** to cancel a drag. If the graph loses focus during the drag,
releasing the pointer also restores the card without changing the shader.

This works for math operations and checked single-input helpers in the
same block when the graph can identify one input to leave behind. Literal
settings travel with the operation. You can also drag a loose draft by its
title. For a wired draft, both sides must be connected so Tua can reconnect
its former consumers. When you move a draft onto a GLSL wire, its old
consumers keep the original channel if the source precedes the entire
edit. If the edit could change that source, disconnect it first.
A draft dropped on a draft wire stays editable on the canvas.

Hover a palette item to see its wire type. The incoming value and the
result must both match the wire and be available in the current shader
stage. **Multiply** uses the value as **A** and starts **B** at `1.0`.
**Step** and **Smoothstep** use **X**. You can edit the other inputs
afterward. For operations with multiple outputs, place the card on empty
canvas and choose a channel explicitly.

You can also drop an earlier, single-input helper with a matching return
type onto a GLSL wire. Tua checks its scope and body before applying the
edit. Dropping a built-in operation on a draft wire keeps the chain in
draft form until you connect it to GLSL.

### Inspect a value along a wire

Drag **Code Preview** from the palette onto an existing wire. Release when
the wire highlights. Tua connects **In** and **Out** on that branch and
leaves other consumers connected directly. Drag the preview by its header
onto another wire to inspect that connection instead.

Click **Frame branch** on the preview to see the card, its inputs and
where its result goes. When you dropped the preview onto one wire, other
uses of that output stay out of the frame calculation. A pinned preview
frames its original card even if you have selected another one.

You can also place **Code Preview** on empty canvas and connect an output
to **In** to see the GLSL that produces that value. The preview follows
the wire when you select other cards. It includes earlier local declarations
that Tua can trace to the expression and leaves out downstream calculations.

Try this in `examples/features/src/assets/subgraphs.glsl`. Connect **uv → X**
to **In**. The preview shows `uv.x`. Drag **Out** to **Cosine → Angle**.
The result is `cos(uv.x)`. The preview passes along the original float,
so using **Out** has the same scope and type checks as wiring **X** directly.
You can also inspect a draft chain before it writes any GLSL.

Connecting **In**, moving the card, disconnecting the preview or removing
it leaves the shader and undo history alone. Existing connections appear
directly again when you remove the preview. Connecting **Out** to a new
shader input is a normal undoable edit.

With **In** disconnected, the preview follows your selection. Press **P**
on a shader card to pin its exact source range. **Unpin** follows selection
again. **Copy Snippet** copies the preview, **Copy GLSL** copies the whole
document, and **Open Source** jumps to an authored value.

### Add nodes and reuse a subgraph

Select the wave shader’s `0.01` card and choose the node palette button or
press **Shift+A**. Search for **Multiply** and press Enter. The selected input
becomes `(0.01 * 1.0)`. Edit the new factor on its number card. You can also
drag a palette item onto a highlighted card, a matching input, a wire or empty
canvas. The pointer shows whether the spot accepts the node, and a drop that
cannot land says why. The drop target determines where the new expression
belongs in GLSL. Dropping on empty space places a draft and leaves the shader
alone. Press Escape or release over the palette to cancel.

Use **Nodes** to browse operations and subgraphs or **Effects** to find
pixel presets you can drop on **Texel**. **All** searches both lists.
Switching filters keeps your search. The expand and collapse buttons beside
**Node palette** act on the categories in the current filter.

### UV transforms

Drop **Rotate UV** on the wire entering **Sample Texture → UV**. Its angle
is in radians around the center of the texture. **Twirl UV** fades that
rotation to zero at radius 0.5. **Zoom UV** scales the distance from the
center, so 0.5 gives a twofold zoom. **Flip UV** exposes separate X, Y and
XY results. **Polar Coordinates** returns twice the radius and the angle in
turns shifted by 0.5. At the center it returns (0, 0.5).

**Tiling And Offset** multiplies before adding the offset. The sampler's wrap
mode determines what happens outside the unit square. These pixel nodes use
the effect's texture coordinates until you connect a different vec2.

### Pixel effects

**Texture Strength** scales RGB and raises alpha to the supplied Power plus
one. **Opacity** changes only alpha. **Hit Flash** and **Vignette** keep
alpha. **Dissolve** uses Cut and Soft to reveal a noise pattern with a colored
edge. Unwired Color inputs sample the sprite at the effect's original UV.

**Centered UV** gives both the signed offset and its length. **Fresnel / Rim
2D** makes a radial mask. **Pixelate** uses the render target dimensions on
each axis. **Sprite Outline** samples eight neighbors at a screen-pixel
distance using UV derivatives. **Chromatic Aberration** shifts red and blue
in opposite directions around the offset center. The generated sprite
argument follows the Image parameter even when you rename it.

Connect a time uniform to **Wave Distort** or **Water Displace** for motion.
**Masked Water** keeps the original color if either alpha falls below Mask.
For a separate noise image, wire **Water Noise UV** to **Sample Texture**,
connect an Image extern to Texture and send its RGBA to **Water Displace V2
→ Noise**. Feed the resulting UV into the sprite sampler. Changing Noise W
or Sprite W changes the repeat rate.

### Fake 3D sprites

From `examples/features`, run `tua build` and `love build --billboard`.
Open `src/assets/billboard.glsl`, change **Billboard UV → Perspective**
from 0.65 to 0.0 and rebuild after saving to remove the perspective effect.

Connect **Billboard UV** to **Sprite Texture Sample** using both UV and Mask.
The sampler clamps the coordinates and multiplies alpha by Mask. Connect
the billboard's Depth to **Fake Depth Shade** for lighting from screen-space
depth derivatives, or to **Billboard Shadow** to vary its offset. Shadow
returns straight RGBA and a separate soft mask. **Parallax UV** exposes
both the displacement and the shifted coordinate.

**Atlas Slice UV** indexes from zero across each row. Its Mask tests local
coordinates before clamping. Depth runs from zero to one across the grid.
**Stacked Sprite Sample** uses the first 1–16 available cells, composites
front to back, and returns straight RGBA, an alpha threshold mask and the
maximum alpha-weighted layer depth. Connect an Image extern to Atlas to
sample a different sheet from the drawn sprite. Use nearest filtering or
padded tiles to avoid linear filtering across cell boundaries.

### Color tiles example

From `examples/features`, run `tua build` and `love build --tiles`. Open
`src/assets/color-tiles.glsl` in Shader Graph. **Tiling Symmetry** sends
its cell index to **Random Color** and local coordinates through **Complex
Multiply** to scale the sprite. Change **Quaternion From Angle Axis → Angle
Deg** from 15 to 45 and rebuild after saving. The sprites rotate inside
their cells while each background keeps its original color.

### Complex numbers

Use vec2 for (real, imaginary). **Complex Conjugate** flips the imaginary
sign. **Complex Multiply** by (0, 1) rotates by a quarter turn. **Complex
Reciprocal** and **Complex Divide** floor the squared denominator at
0.000001, so a zero denominator yields (0, 0).

**Complex Exp**, **Complex Log** and **Complex Power** use radians and the
principal phase. At zero, Log uses a magnitude of 0.001 and a phase of zero.
Power returns one for a zero exponent and zero for a zero base with a
nonzero exponent. Exponential magnitudes use a bounded exponent to keep
large results finite.

### Quaternion rotations

A quaternion is a vec4 in (x, y, z, w) order. Connect **Quaternion From
Angle Axis** to **Quaternion Rotate Vector → Q** to rotate a vec3. A
positive 90° rotation about Z maps X to Y. **Quaternion From Euler**
applies Z, then X, then Y in degrees. **Quaternion Multiply** applies Q
first, then P. **Quaternion Inverse** undoes a unit rotation.

**Quaternion To Angle Axis** gives separate degree and vec3 outputs.
**Quaternion From To Rotation** chooses a perpendicular axis for opposite
directions. Zero directions use X, a missing rotation axis uses Z and a
zero quaternion falls back to identity. **Quaternion Slerp** takes the
shorter arc and clamps T to 0–1.

### Symmetry and tiling

**Reflection Symmetry** folds UVs along a line through Position. Direction
runs along the line and Glide shifts the reflected half. **Rotation Symmetry**
repeats a sector around Position. Angle Rad sets its start and Order sets
the number of copies. Both nodes default to the center of the sprite.

**Tiling Symmetry** uses mode 0 for square rows, 1 for hexagons, 2 for
triangles and 3 for herringbone. Cell Size controls spacing. Offset shifts
each successive square row. Wire **Tile UV** into a texture sample for the
local coordinate around (0.5, 0.5), **Cell Index** into a seed for a stable
value per tile, or **Cell Pos** into a calculation that uses the tile center.
Tile UV retains the scale of the original UVs.

### Seeded random values

Connect **Tiling Symmetry → Cell Index** to Seed for a repeatable value
per cell. A constant vec2 gives the same result across the draw. The hash
uses floating-point trigonometry, so identical seeds can differ across
graphics drivers.

**Random Integer Range** produces a float with an integer value from
ceil(Min) up to, but excluding, ceil(Max). An empty range returns ceil(Min).
**Random Circle** and **Random Sphere** sample the interior in mode 0 and
the boundary in mode 1. **Random Rotation** returns a unit quaternion.
**Random Color** produces RGB and HSV from one sample. Hue wraps around
one, so Min HSV (0.9, 0.5, 0.8) and Max HSV (0.1, 1, 1) span red.

### Eclipse example

Run `tua build` and `love build --eclipse` from `examples/features`. Open
`src/assets/eclipse.glsl` in Shader Graph. Follow the sun and moon into
**SDF Boolean**. Its **Diff A-B** output feeds **SDF Sample** to draw
the crescent. **Union** feeds **SDF Sample Strip** to outline the pair.
Change the moon's **SDF Circle → Radius** from 0.268 to 0.18, save and
rebuild. The moon now fits inside the sun, leaving a bright ring. The
satellite still follows the one-pixel orbit drawn by **Pixel Circle**.

### Screen-print example

Run `tua build` and `love build --print` from `examples/features`. In
`src/assets/screen-print.glsl`, **Gradient Noise** shapes the ridge and
**Ripple** moves the **Sine Waves** mask across the water. Stop the motion
by setting Amp to zero. Double **Halftone Color → Scale** from 0.75 to
1.5 to halve the dot spacing. Save the shader and rebuild to see the
change in the running demo through ShaderScan.

### Noise and tiles

These pixel nodes use the effect's texture coordinates until you connect
a different vec2. **Simple Noise** hashes the coordinates into fine grain.
**Gradient Noise** smoothly interpolates lattice values. **FBM Noise**
combines four octaves, doubling frequency and halving weight at each step.
**Voronoi Cells** measures distance to the nearest neighboring site.
Increase **Scale** for smaller features. **Checkerboard** averages across
the pixel footprint when checks get small.

**Ripple** moves U by a sine of V. Connect an extern to Time to animate it.
**Truchet Tiles** uses Position plus Time × Scroll. Tile Mode 0 makes
squares, 1 makes triangles and 2 makes hexagons. Size is the cell scale
in UV units. Seed controls the layout, Rotate and Reflect enable random
orientations, and Width sets the arc half-width. The three outputs share
one calculation. Use **Tile UV** to sample a texture, **Index** to choose
a variant from zero through Variants minus one (1–16 variants), or **Mask**
to blend along the arcs. Choose the Noise node for these sockets and the
Pattern preset to replace a whole shader.

### Pattern masks

**Zig Zag**, **Sine Waves** and **Round Waves** repeat along U. Wavelength
sets the horizontal period. Amplitude controls the vertical excursion.
Round Waves caps each arc at a semicircle. **Dots** takes horizontal and
vertical spacing, a horizontal offset per row and a radius. These masks
use UV units and pixel derivatives to soften edges.

**Spiral** and **Whirl** wind around the origin. Connect the first output
of **Centered UV** to move the origin to the middle of the sprite. Widths
sets the bright and dark band sizes in that order. Use UV units for waves
and Spiral, degrees for Whirl. The Whirl input adds degrees of rotation
per unit of radius. Try widths `20 40` and Whirl `-120` for six curved arms.

### Halftone screens

Insert **Halftone Mono** on a float wire, or place **Halftone Color** on
the RGBA wire from **Texel** to the fragment output. Color screens red,
green and blue separately and keeps alpha. Mode 0 uses circles, 1 blends
between dark and light dots, and 2 uses squares. Offset is the direction
and spacing of the grid in UV units. For example, `0.02 0` places 50 dots
across the texture at Scale 1. Increase Scale for finer dots. To line up
all three screens, give Offset R, G and B the same vector.

A zero offset or nonpositive scale passes the input level through. When
the spacing falls below one pixel, the screen fades to the input level
to limit flicker.

### Pixel Perfect masks

These pixel-stage nodes return 1 on the mark and 0 elsewhere. They use
the local UV change across a screen pixel, so zooming in keeps the marks
one pixel thick. Connect a mask to **Mix → T** to switch between two scalar values.

- **Pixel Point** marks the pixel containing Position. **Pixel Point Grid**
  repeats it in both directions. Width sets spacing in UV units.
- **Pixel Ray** draws through Position in both directions. A zero Direction
  leaves the mask empty. **Pixel Line** stops at A and B. Equal endpoints
  give a point. **Pixel Rays** and **Pixel Lines** repeat perpendicular to
  their direction, with Width setting the distance between copies.
- **Pixel Circle** and **Pixel Polygon** draw outlines. Polygon Radius
  measures from Center to a side. Angle rotates the polygon in degrees.
  Sides rounds to a whole number with a minimum of three.

The default UV is the effect's third parameter. A non-square texture
stretches a UV circle. Scale the coordinates about the center to compensate.

### Signed distance fields

A **signed distance field** (SDF) is a float. It is negative inside a shape,
zero on its edge and positive outside. Start with **SDF Circle**, connect
its SDF output to **SDF Sample** and use the resulting Mask to blend values.
The shapes use the effect UV by default.

**SDF Line** is a vertical band centered on Position with the specified
full Width. **SDF Rectangle** also uses full Width and Height. For **SDF
Polygon**, Radius measures to a side. Rectangle and Polygon expand the
shape outward by Corner R and round its corners.

**SDF Sample** fills the shape. A positive Offset expands the fill.
**SDF Sample Strip** covers the distances between Min and Max. Try
`-0.01` and `0.01` for a stroke centered on the edge. Equal or reversed
limits give an empty mask. Both samplers estimate coverage across a screen
pixel, including narrow strips between sample centers.

### Combining distance fields

Connect two signed distances to **SDF Boolean** or **SDF Soft Boolean**.
**Union** includes either shape, **Intersect** keeps their overlap and
**Diff A-B** cuts B out of A. These outputs are still distances. Connect
them to **SDF Sample** for a fill or **SDF Sample Strip** for an outline.
Reusing several outputs shares one call.

Soft Boolean rounds the join within the Smooth distance. Zero or negative
Smooth gives the exact hard result. Swap A and B to reverse the cut.

### Color and Composite nodes

Run `tua build` and `love build --colors` from `examples/features`. Open
`src/assets/color-layers.glsl` and set **Effect Mix → Opacity** to `1.0`.
The left edge keeps the original color and the right edge gets the full
hue rotation. Save and rebuild to see the change in LÖVE.

**Color** includes Desaturate, Hue Shift (turns), Invert Color, Contrast,
Posterize, Brightness and Gamma Correct. They keep alpha. Multiply Color
multiplies all four channels. Blend Add saturates all four, while Blend Screen
and Blend Overlay use the greater alpha. Try dropping **Invert Color** onto
a texture wire, then set **Amount** to `0.5` for neutral gray. Choose the node
under **Color** for an operation, or the diamond under effects for a preset.

**Lab Convert** takes linear RGB (`0`), CIE Lab (`1`) or LCh (`2`) for
**From** and **To**. The white point is D65. LCh stores hue in radians.
Keep Lab and LCh values in floating-point wires until conversion back to
RGB. **Lab Complementary** flips both chromatic axes. **Lab Split Scheme**
rotates hue in both directions by the supplied angle in degrees. **Lab Dual
Scheme** returns the positive rotation, the opposite color and the rotated
opposite. Each output retains the original alpha.

**Composite** treats A as the foreground and B as the background, both
straight RGBA. Mode rounds to Over (`0`), In (`1`), Out (`2`), Atop (`3`)
or XOR (`4`). **Effect Mix** interpolates all channels by mask × opacity.
**Blend Modes** also weights by layer alpha. Choose Normal, Multiply, Screen,
Overlay, Add or Difference from its outputs.

- **Alpha Mask** returns coverage and an RGBA result with scaled alpha.
  **Color Key Mask** uses RGB distance and scales all four channels.
  **Luma Mask** measures linear luminance. **Mask Range** accepts reversed
  limits. Set **Invert** to `1` to reverse a mask.
- **Mask Combine** exposes Multiply, Add, Max, Min and Subtract. Each
  input and output stays in the range 0–1.
- **Gradient Map** interpolates two colors. **Color Ramp** adds a middle
  stop and an adjustable midpoint. Both interpolate alpha too.
- **Palette Swap** matches up to three source colors. Increase **Pairs**
  to enable B and C. Overlapping matches blend by weight. **Mask** shows
  the matched coverage before **Strength**.

Tua writes ordinary GLSL helpers before the caller. Identical definitions are
shared. Editing a helper in source turns it into a custom function and leaves
its callers intact. A new node gets a fresh name if necessary. Focus a helper
or switch to Syntax to inspect its implementation.

The palette groups arithmetic, range, trigonometry, and interpolation nodes.
Search for `linear interpolation` to find **Lerp** (GLSL `mix`), or try
`resolution` for **Screen Size**. The connection picker uses the same
keywords and shows only eligible sockets. A highlighted name can match a
synonym. When a completion appears, **Tab** fills the search box and keeps
focus there. Press **Enter** separately to use the first result.

Use the book button beside **Sine** in the palette, or select a Sine card
and click the same book in the Inspector header. Both show the float
input and output, the available stages and the same calculation in radians.
At zero, `sin(0.0)` returns `0.0`. Press **Escape** to return to the graph.
The examples work offline and leave drafts and GLSL untouched. They use
sample inputs, so they stay the same as you edit your shader. **Presets**
also offers examples, including **Vertex Wave**. Multi-output examples
show the first output and list the types of all the ports.

**Shared constant** turns a scalar literal into a local constant you can wire
to other inputs. Select **Create subgraph** on the new Multiply card and name
it `tuaGain`. Tua moves the calculation into a regular GLSL helper and replaces
the original calculation with a call in the same undo step.

```glsl
float tuaGain(float value)
{
    return value * 1.0;
}
```

The first float literal supplies the input for a calculation made of literals.
If the calculation uses one recognized local constant or helper parameter,
that value supplies the input instead. Selecting a single literal creates a
pass-through helper that you can extend by applying nodes to `value`.
Saved labels and descriptions follow their operations into the helper.
If a labeled literal becomes the input, look for its details on **value**
inside the helper.
Use a unique name beginning with `tua`, followed by letters or digits.

Choose **Subgraphs** to focus a function, or **Open ↗** on a call to visit
its definition. Choose **← All GLSL** to return. Drag **tuaGain** from the
palette to `20.0` to reuse the same helper. Both calls follow edits to its
body, even after reopening the shader without layout metadata.

### Extract a helper with multiple results

Open `examples/features/src/assets/subgraphs.glsl` in Shader Graph. Try giving
`signalA(x)` and `cos(y)` different labels and descriptions in the Inspector.
Click the first call, then Shift-click the second. Choose **… → Extract selection**,
name the helper `waves` and choose **Preview**. Check the new signature
and both local variables before choosing **Apply to GLSL**.

```glsl
float waves(float x, float y, out float tuaOut1)
{
    float a = signalA(x);
    float b = cos(y);
    tuaOut1 = b;
    return a;
}
```

Open `waves` to see the saved labels and descriptions on the original calls.
Nested operations keep their own details too. The new call has its own label.
Undo returns the nodes and their details to the caller.

The first result initializes `a` at the call site. The second writes `b`
through an `out` argument. You can wire either result into a later statement
in the same block while its local still holds the original value. If the
shader overwrites one result, later reads stop tracing back to that port.
Use a separate local for the new value if you need both. The generated
GLSL calls the helper once. Use **Open ↗**
to see the helper's input and output cards. Follow a nested call and choose
a breadcrumb to return to the same instance.

- Select the call and choose **Inspector → Add linked instance**. Supply
  values in scope before the caller's final return. You can also drag the
  helper from the palette onto the canvas to choose a caller and arguments.
  The new result locals are available to wire after you confirm the preview.
  All instances follow edits to their shared definition. Existing calls keep
  their own labels and descriptions. The added call starts without a note.
- Use **Edit interface** to rename the helper or a port. Try labeling both
  calls differently, then rename the helper and change an input to a control.
  After applying, check each call and open the helper. Labels and descriptions
  stay with their calls, ports and operations through undo and redo.
  A float or bool control stores its reset value in a GLSL comment such as
  `float /*tua:control=0.5*/ amount`. Each call still passes an explicit
  value. Converting an input keeps each call’s arguments. Select **Replace
  values** to reset literals in all calls for that input. Later default edits
  update literals matching the previous default and keep overrides.
  Switching a control between float and bool requires **Replace values**
  for each changed port. This resets every call, including overrides, to
  the new default. Cancel to leave all arguments untouched.
  Review all calls before applying a type, role or default change.
  Tua refuses changes that would discard a connected expression or require
  guessing which overload to update.
- Choose **Detach instance** to give one call its own definition and
  private copies of its helper dependencies. The selected call keeps its
  label and description. Open the private definition to see copies of the
  saved labels and descriptions on its nodes and nested helpers. You can
  edit these details independently. Other instances still use the original
  helpers, and externs stay shared. Undo and redo restore the corresponding
  notes along with the call.
- Choose **Palette → Custom GLSL function** to insert one named definition.
  Preview checks syntax, typed expressions, dependencies and returns. Fix
  reported problems before applying. Run the shader in LÖVE to check it
  against your target graphics driver.

Structured edits support straight-line expressions and consecutive local
declarations with known types. Helpers use a typed return and optional
single-write `out` parameters. Keep overloads, `inout`, early exits,
ambiguous mutations and conditional compilation in GLSL. The graph still
offers source editing. The existing single-float palette shortcut can wrap
an input in an earlier helper with one plain float parameter and result.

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
    love.graphics.setShader(shaders.s.water)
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

For example:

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

Call `shaders:update(dt)` from `love.update` to poll the shader and its includes
for edits. A successful compile replaces `shaders.s.water`; a compile failure
keeps the previous shader active and prints a source-mapped error. Use the
shader through `shaders.s.<name>` so drawing code sees the replacement rather
than a shader value cached before the edit. Polling checks file contents every
250 ms and does not require `tua dev`.

Set `scanner.on_compiled` before loading when a shader needs textures or
uniforms restored. The callback receives `(name: string, path: string,
shader: Shader, previous: Shader | nil)` after compilation succeeds but before
`scanner.s[name]` changes. `previous` is `nil` on the first successful load;
on reload it is the still-active shader. For example:

```tua
local shaders = ShaderScan.new()
local elapsed = 0
shaders.on_compiled = function(name: string, path: string, replacement: Shader, previous: Shader | nil)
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

The callback's return value
does not affect activation.

If the first load fails during development, catch the load error so the game
continues to call `update`. The scanner remembers the failed shader and retries
when its file or an included file changes:

```tua
local ok, message = pcall(function()
    shaders:load_shader("water", "shaders/water.glsl")
end)
if not ok then print(message) end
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
    if key == "r" then screen.retry() end
    if key == "escape" then screen.cancel() end
end
```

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
