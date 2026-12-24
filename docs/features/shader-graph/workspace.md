---
icon: lucide/monitor
---

# Canvas and previews

Use these controls to explore large shaders, organize your work, and test how an effect looks before running your game. See [Build and edit a graph](editing.md) for changes to GLSL.

## Views, inspector and selection

### Compact and Syntax views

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

### Toolbar and Inspector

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

### Select and move cards

Use the pointer and hand tools in the lower right to switch modes. With the
canvas focused, press **V** to box-select or **H** to pan. Hold Space to pan
temporarily. Shift-click or Ctrl/Cmd-click toggles a node. Shift+Arrow extends
keyboard selection, Ctrl/Cmd+A selects the visible graph and Escape clears it.
Drag selected nodes together or press Alt+Arrow to nudge the group. Authored
nodes need stable layout keys. Nudging them or dropping them on empty
canvas changes only the layout. Dropping onto a highlighted wire can edit GLSL.

## Preview rendered values

### See the result of a calculation

The **Pixel Color** card shows a small preview of the final shader. Hover
another card and choose its eye button to preview that value. Use
**Selection actions** to show or hide previews on selected cards or all
cards in the view.

| Value | What the preview displays |
| --- | --- |
| Float | Grayscale |
| `vec2` | Red and green channels |
| `vec3` | RGB |
| `vec4` | RGBA over a checkerboard |
| NaN or infinity | Magenta |

A value inside an `if` appears only where that branch runs. A loop value
shows its first iteration. A helper value shows the first call per pixel by
default. Open the helper from a call's card to see that call instead, or
choose a **Call site** in the Preview tab; cards and the tab show the same
call.

Previews use the LÖVE 11.5 GLES program, drawn with WebGL on a sample picture
by default. The picture has several hues, a black to white ramp, sharp edges,
fine detail and transparent areas, so most effects are visible right away.
Choose **Square** under **Scene → Sprite** for plain white. Previews leave GLSL, undo history and the saved file unchanged.
The optional layout file remembers which cards display previews.

### See what the vertex stage does

`position()` runs once for each vertex, so its values are drawn on a 16 × 16
mesh and blend between the vertices. The **Vertex Position** card shows the
sprite's new shape with the mesh lines over it. These previews leave a margin
around the sprite for vertices that move.

Select a dashed stage wire to compare its two ends in the Inspector. Dots show
the value at each vertex, and the picture beside them shows what the pixel
stage reads after blending.

`love.graphics.draw` gives a sprite only 4 corners, so a smooth bend needs a
subdivided `love.graphics.newMesh` in your game. Set **Mesh** in the Preview
tab to **4 corners, like a sprite** to see the difference, or choose a grid to
draw Pixel Color on it too.

#### Shaders with several versions of position()

Vertex previews need exactly one `position()`, unguarded or inside
`#ifdef VERTEX`. If other `#ifdef` blocks define several, Shader Graph cannot
tell which version your game uses, so those values have no eye button. The
Preview tab lists their lines and the reason. Pixel previews keep working.

An `#ifdef` inside `position()` is fine: turn the macro on under **Defines** to
preview that branch. To switch while the game runs, keep one `position()` and switch with a value the
game sends:

```glsl
extern number wobble; // 0 turns the effect off

#ifdef VERTEX
vec4 position(mat4 transform, vec4 pos)
{
    float bend = VertexTexCoord.y * 8.0;
    pos.x += bend * wobble;
    return transform * pos;
}
#endif
```

Change `wobble` under **Runtime inputs** to compare them.

### Tune a value live

Drag a number sideways on a card, in **Controls** or in preset controls.
Open previews follow the drag and releasing applies one undoable GLSL edit.

| Action | Control |
| --- | --- |
| Adjust faster | Hold Shift while dragging |
| Adjust more precisely | Hold Alt while dragging |
| Cancel the drag | Escape |
| Preview a typed number | Type in the field, then press Enter to apply |

Picking a color previews it too. Closing the picker applies one edit.
Numbers in `position()` and in helpers shared by both stages also preview
live. Previews wait for the edit when GLSL requires a constant (a `const`
initializer or loop header) and inside macros. A draft card has nothing to
preview until you connect it.

### Preview panel

[![Shader Graph with the Pixel Color preview, custom sprite and scene settings](../../assets/shader-graph/graph-preview.png)](../../assets/shader-graph/graph-preview.png)

*Previewing the wave shader on the project sprite, with the scene and display settings alongside the graph.*

Open **Preview** beside Inspector and Controls for a larger view of the
selected value. When nothing previewable is selected, it displays Pixel Color.
Choose **Pin** (or Ctrl/Cmd+Shift-click a card) to keep a value visible
while selecting others. **Show card** jumps back to the previewed card.
**Save image…** exports a PNG containing the pixels a LÖVE Canvas would hold.

| Section | Settings |
| --- | --- |
| **Scene** | Sprite shape or **Custom asset…**, size, quad, mesh, background, tint (`love.graphics.setColor`), blend mode, filter, wrap, screen or Canvas target. Choose transparent to view Canvas pixels. |
| **Display** | Isolate one channel as gray, **Signed** maps −1…1 to 0…1, **Range check** colors above 1 orange and below 0 blue, **Zoom** magnifies pixels 2× or 4×. |
| **Time** | Play, pause, speed and elapsed seconds for the `time` uniform and [moving inputs](#make-a-number-move). |
| **Defines** | Enable macros tested by `#ifdef`. Cards in a block that is off are dashed and dimmed. Previews always define `TUA_PREVIEW`; use it for a preview-only stand-in for game data. |
| **Updates** | Enable or disable **Live update**. When disabled, results are marked out of date until **Refresh now**. |

These settings affect the editor preview only.

**Quad** takes the x, y, width and height you would pass to
`love.graphics.newQuad`, in image pixels, to preview one frame of a sprite
sheet. Empty fields use the rest of the image, and **Whole** clears them.
A `vec4` input with "quad" in its name, such as `spriteQuad`, follows these
fields. See [Sprite sheets](nodes.md#sprite-sheets).
**Size** sets the longest side the sprite is drawn at. Use it when a shader
reads screen coordinates or `love_ScreenSize`, or to keep the shape of a
sprite that **Fill the preview** would stretch to a square. **Wrap** decides
what a shader reads outside an image, as `Image:setWrap` does, and applies to
the sprite and to `Image` inputs. VS Code cannot repeat an image whose sides
are not powers of two when the shader also uses `dFdx`, `dFdy` or `fwidth`;
the preview says so instead of drawing a wrong result.

### Shaders that only run on desktop

Desktop LÖVE accepts GLSL that phones and browsers reject, such as `x * 2`
with a `float`, `extern number strength = 2.0;` or a loop that ends at an
input. The preview draws these shaders the way desktop LÖVE does and adds a
note such as "Won't compile on mobile or web, line 12: …".

If your game targets those platforms, choose **Fix for mobile and web…** below
the note. It writes out the whole-number conversions that desktop LÖVE makes by
itself, such as `x * 2.0`, and changes `1.5f` to `1.5`. You see each changed
line, and whether the result then compiles, before you choose **Apply**. The
picture on desktop stays the same, and one undo restores your text.

Some problems need your own change, and the review names the first one left.
Send an extern's default from Lua, or give a loop a fixed limit. The button is
hidden when there are no numbers to convert.

In previews of desktop-only and `#pragma language glsl3` shaders, a loop without
a fixed end stops after 20,000 steps, so an input cannot freeze the editor. The
running game has no such limit.

### Preview void effect() and position() alone

`void effect()` previews the color it writes to `love_PixelColor`. When it
writes several canvases, choose one with **Canvas** above the picture. A shader
with only `position()` draws the sprite with LÖVE's default pixel stage.

### Preview a shader that draws twice

Some effects, such as [Bloom](nodes.md#bloom), draw with one shader twice and
add the result to the picture. When a shader has a `vec2` input named
`passDirection`, **Pixel Color** does the same: it draws across and then down at
half size, and adds the glow to the sprite on black. **Passes** shows the
finished picture, the first draw or the second.

Other cards show the first draw, or the second when you choose it. You don't
set `passDirection` yourself, because the preview sends it before each draw.

### When the game can look different

Some GLSL mistakes look fine in a preview and wrong in the game, because WebGL
starts variables at 0 and keeps array indexes in range. LÖVE does neither. The
Preview tab names the line when:

- **A variable is read before it has a value**, such as `float sum;` followed by
  `sum += x;`. **Set starting value** below the note writes it for
  you.
- **The shader divides by an input that is 0.** LÖVE inputs are 0 until the game
  sends them, so send a value before the first draw.
- **An index is past the end of an array.** `int(color.r * 16.0)` is 16 for white,
  and the last index of `palette[16]` is 15. This note appears for Pixel Color,
  with the current sprite and inputs.

The Preview tab also tells you when `love.graphics.setColor` does nothing,
because `effect()` draws the sprite and never uses its first input. Choose
**Multiply by the drawing color** to add it to every result. Leave it as it is
for a full-screen effect that should ignore the color.

It also tells you when the game sends a `vec2` that only holds the screen size,
such as `resolution` in `screen_coords / resolution`. LÖVE already has that as
`love_ScreenSize.xy`, and it is also right when you draw to a Canvas. Write
`love_ScreenSize.xy` instead, then remove the `shader:send` call from your game:
LÖVE stops with an error when the game sends an input the shader no longer has.
A size that the shader uses with texture coordinates is often an image's size, so
the Preview tab leaves it alone.

Fine noise can also differ slightly between computers. Rounding changes with the
graphics driver, and a noise function magnifies it. On a Mac, LÖVE's OpenGL
driver gives `cos(0.5)` as 0.8782 when it is written as a constant; the correct
value is 0.8776. Write the number itself, such as `0.87758256`, if a pattern must
match everywhere.

### Messages in the Preview tab

| Message | Meaning |
| --- | --- |
| One color everywhere | The shader draws, but every pixel is the same. Try another sprite or change the inputs. Shaders for 3D models or sprite atlases often need data that only the game has. |
| Out of date | The GLSL is incomplete, or **Live update** is off. The picture shows the last complete version. |
| VertexNormal reads 0 here | The shader reads a vertex attribute that only a custom mesh has. `love.graphics.draw` with a sprite supplies positions, texture coordinates and colors. |
| This shader draws an ArrayImage | The shader's main texture is an `ArrayImage`, `CubeImage` or `VolumeImage`, and the preview's sprite is one picture. |
| The GPU was reset | Drawing took too long. Edit the shader or choose **Refresh now** to try again. |

### Test runtime inputs

The **Runtime inputs** section lets you simulate each extern or uniform
as the game would send it. Each input starts from the first of these and
shows which one it used:

1. The active test set.
2. A literal `shader:send` in game code.
3. The default in the shader, as in `extern number strength = 2.0;`.
4. A sample value. Sizes use the sprite's or the preview's size, `time` is 1,
   colors are orange, and other numbers lie between 0 and 1.

LÖVE reads 0 for an input until your game sends it, so a sample can look
different from the running game. Choose **Reset to zero** to see what LÖVE
draws before any `shader:send`.

An unsent Image is white in LÖVE. When the name suggests a normal map, a
distortion map, a palette or noise, the preview draws a sample image instead.
Choose a project image to replace it, or **White** to see what LÖVE draws.

Every `vec3` and `vec4` input has a color swatch beside its numbers. Alpha
stays a number.

#### Make a number move

Each `float` and `int` input has a menu beside its number. Choose how the value
moves, and the preview starts playing:

| Motion | What it does | Use it for |
| --- | --- | --- |
| Fixed | Keeps one number | Comparing settings |
| Time | Counts seconds | Inputs such as `time` or `clock` |
| Sine wave | Swings smoothly from **From** to **To** and back | Pulsing glow, breathing |
| There and back | Follows a curve to **To**, then returns | Hover and bounce effects |
| Loop | Follows a curve to **To**, then starts again | Dissolves, wipes, scans |
| On and off | Switches between **From** and **To** | Blinking, hit flashes |

**Seconds** is the length of one full cycle. The graph shows one cycle, with a dot
at the current value. There and back and Loop also let you pick a curve. The
curves are the same as [`Tween.easing`](../tweening.md#chain-settings).

**Play**, **Speed** and **Seconds** under **Time** control every moving input.
Pause and type a second to look at one moment. **Copy as Lua** writes the same
motion for your game:

```lua
shader:send("amount", 2 * Tween.easing.quadin(love.timer.getTime() / 2 % 1))
```

A curve other than `linear` needs [Tween](../tweening.md) in the copied code.
Motions never change your GLSL. To move a number written in the shader, select
its card and choose **Expose as extern** in the Inspector first.

#### Save your values

1. Choose **New** or **Duplicate** to make a named test set.
2. Change numbers, colors or Image bindings. Choose a project image for
   a texture uniform. Missing images fall back to white and show a warning.
3. Switch between test sets to compare your results.
4. Choose **Copy as Lua** to copy `shader:send` calls for the values shown,
   samples included. For a shader that draws twice, it also copies the Canvas
   code.
   The copied code loads chosen images with `love.graphics.newImage`.

Test sets are stored in the optional `.tuashader` layout. Game builds and
packages exclude that file. Check your effect in stock LÖVE with the game's
actual uniforms, textures and graphics driver.

## Navigate the graph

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

## Find a node in the graph

[![Find in Graph showing matching Multiply calculations with function names and line numbers](../../assets/shader-graph/graph-find.png)](../../assets/shader-graph/graph-find.png)

*Find operations by name across the current graph, then jump to a specific calculation or its GLSL.*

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

## Trace a connection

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

## Inspect a value along a wire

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

## Label and describe a node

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

## Organize the canvas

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
