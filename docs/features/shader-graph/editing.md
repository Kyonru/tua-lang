---
icon: lucide/git-branch
---

# Build and edit a graph

Build expressions from typed nodes, edit existing calculations, and expose values to your game. Start with the [first shader walkthrough](index.md) if you are new to the canvas.

| Goal | Action |
| --- | --- |
| Change a literal | Edit the number or value field on its card |
| Add a calculation | Open the palette (Shift+A) and place a draft |
| Share a value | Drag an output to a matching input |
| Supply a value from the game | Expose as extern or + Parameter in Controls |
| Reuse a branch | Copy and paste selected cards or [create a helper](stages.md#create-and-reuse-a-helper) |

## Find operations and examples

The palette groups arithmetic, range, trigonometry, interpolation and other
operations. Use search to find nodes by name, synonym or purpose. The
connection picker uses the same keywords and shows only eligible sockets.

<div class="grid" markdown>

<div markdown>

**Find a node**

[![The Node palette filtered to noise operations, with category groups and example buttons](../../assets/shader-graph/graph-palette.png)](../../assets/shader-graph/graph-palette.png)

Search for `linear interpolation` to find **Lerp** (GLSL `mix`), or try
`resolution` for **Screen Size**. Press **Tab** to fill a suggested
completion and **Enter** to use the first result.

</div>

<div markdown>

**Read a node's example**

[![Sine node example showing typed ports, radians and GLSL](../../assets/shader-graph/graph-node-example.png)](../../assets/shader-graph/graph-node-example.png)

Use the book button beside **Sine** in the palette, or on a Sine card in the
Inspector. The example shows its float input and output, available stages
and calculation in radians. At zero, `sin(0.0)` returns `0.0`.
Press **Escape** to return to the graph.

</div>

</div>

Examples work offline with fixed sample inputs and leave drafts and GLSL
untouched. **Presets** also offers examples, including **Vertex Wave**.
Multi-output examples show the first output and list the types of all ports.

## Share a value in the wave

To share a value, drag from the right port of `20.0` to the **B** port of
the **Multiply** card that uses `0.01` (or `0.02` if you kept the walkthrough edit). Matching ports light up during the
drag. Tua introduces a local GLSL constant and connects both operands to it.
Change the constant on its card to update every connected use. Click **×**
beside an input to disconnect it and keep the current value. A disconnected
constant remains in the shader until you remove it. Undo reverses each step.

Wires connect matching types in simple statements in the same block.
An existing local constant must precede the destination. For shaders with
preprocessor directives other than the language pragma, use **Inspector**
to edit the source or copy a numeric literal once with **Reconnect Input**.
The same fallback is available for expressions that cannot safely be shared.

## Edit values and expose parameters

### Find a binding

Open **Inspector → Controls**. Expand **Runtime inputs**, **Number macros**,
**Local defaults** or **Textures** to see the bindings in that group. Drag the divider or focus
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

### Tune local defaults

<div class="grid" markdown>

<div markdown>

[![Controls showing numeric, vector, color and boolean GLSL defaults](../../assets/shader-graph/graph-controls.png)](../../assets/shader-graph/graph-controls.png)

*The named local defaults in controls.glsl.*

</div>

<div markdown>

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

</div>

</div>

Every `vec3` and `vec4` with a written color has a color picker on its card:

| GLSL | After picking orange |
| --- | --- |
| `vec4(1.0, 1.0, 1.0, 0.5)` | `vec4(1.0, 0.6, 0.0, 0.5)` |
| `vec3(1, 1, 1)` | `vec3(1, 0.6, 0.0)` |
| `vec3(1.0)` | `vec3(1.0, 0.6, 0.0)` |
| `vec4(1.0, 1.0, 1.0, shade)` | `vec4(1.0, 0.6, 0.0, shade)` |

GLSL does not say whether a `vec3` is a color, so positions and directions get
a picker too. A color that is calculated, such as `vec3(shade, 0.0, 0.0)`, has
none.

### Expose and manage uniforms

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

### Bind a texture

For a two-image example, open
[shader_controls.tua](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/shader_controls.tua).
**Choose sprite** shows the draw call. **Choose image** or **Choose noise**
on an Image binding shows how to send an existing project texture.
**Sample at UV** creates a wired Sample Texture draft. No image files
are generated, uploaded or stored in layout metadata.

## Use the parameters declared in your shader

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

## Use LÖVE inputs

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

## Connect typed sockets

### Choose a destination

[![A float output's searchable connection picker showing compatible Multiply inputs and Mark output](../../assets/shader-graph/graph-connect.png)](../../assets/shader-graph/graph-connect.png)

*Click an output socket to see compatible inputs and operations. Mark output lets you finish the connection elsewhere on the canvas.*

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

### Build a branch from an output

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

### Split and combine channels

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

### Convert, mix and disconnect values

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

## Place a draft and preview its GLSL

| Unconnected draft | Authored calculation |
| :---: | :---: |
| [![Unconnected Sine draft card with editable Angle and a discard action](../../assets/shader-graph/graph-draft.png)](../../assets/shader-graph/graph-draft.png) | [![Sine node showing its connected Angle input and float result](../../assets/shader-graph/graph-node-card.png)](../../assets/shader-graph/graph-node-card.png) |
| Edit the input or name a result before connecting. | A connected card represents a calculation in GLSL. |

Press **Shift+A** and drag a node such as **Sine**, **Cosine** or **Float Constant** onto
empty canvas. The **+** beside each item places it at the center. You can also
right-click empty canvas and search for a node. In an empty shader, choose
**Start fragment** for a pass-through effect, or start from a preset.

In the wave shader, drop **Sine**, type `0.5` into **Angle** and press Enter.
Drag the draft’s right port to **B** on the **Multiply** card that uses
`0.01`. The expression now ends in `* sin(0.5)`. Undo restores the original
literal. A draft can replace a matching input in a supported simple statement.
Dropping directly on an eligible card wraps its existing value instead.

A connected **Float Constant** keeps its card. Tua writes it as a variable, such
as `float value = 0.5;`, so you can keep editing it, rename it or wire it to
another input.

Drafts are shared across graph splits. They stay out of GLSL and layout files
until you connect them. **Discard draft** removes one. Closing the document
discards all unconnected drafts. **Clear** asks before removing the shader
source and can be undone in VS Code.

## Add nodes and reuse a subgraph

Select the wave shader’s `0.01` card and choose the node palette button or
press **Shift+A**. Search for **Multiply** and press Enter. The selected input
becomes `(0.01 * 1.0)`. Edit the new factor on its number card. You can also
drag a palette item onto a highlighted card, a matching input, a wire or empty
canvas. The pointer shows whether the spot accepts the node, and a drop that
cannot land says why. The drop target determines where the new expression
belongs in GLSL. Dropping on empty space places a draft and leaves the shader
alone. Press Escape or release over the palette to cancel.

The palette opens on **Nodes**, which lists operations and subgraphs.
**Effects** lists pixel presets you can drop on **Texel**, and **All**
searches both lists. Shift+A always opens the palette on **Nodes**.
Switching filters keeps your search. The expand and collapse buttons beside
**Node palette** act on the categories in the current filter.

## Insert a node on a wire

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

## Rewire an operation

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

## Rename a GLSL variable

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

## Copy a wired selection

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

## Remove nodes and wires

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

## Build and reuse a named vector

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
