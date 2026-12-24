---
icon: lucide/layers
---

# Stages and reusable functions

Learn how the vertex and pixel stages exchange values, and how to extract a calculation into a GLSL function that several nodes can share.

## How the stages fit together

```mermaid
flowchart LR
    Mesh["Vertex inputs"] --> Position["position()"]
    Position --> Geometry["Vertex position"]
    Position --> Varying["Varying (interpolated)"]
    Varying --> Effect["effect()"]
    Texture["Texture and tint"] --> Effect
    Effect --> Pixel["Pixel color"]
```

The vertex stage runs for each vertex of a drawn mesh, while the pixel stage
calculates its visible color. A varying carries a value from the vertex
stage to the pixel stage, interpolated over the triangle. Use a subdivided
mesh for vertex effects that deform a sprite.

## Edit guarded stages

A top-level `#ifdef VERTEX` around `position` or `#ifdef PIXEL` around
`effect` exposes the same typed calculations as an unguarded entry.
The block can also hold that stage's helpers, externs, varyings and constants.
You can connect them inside their own stage. The canvas does not offer them in
the other stage, where they do not exist. Each block can declare the same extern
or varying. To rename one, edit every declaration in GLSL.
Open **Syntax** to see the original directives. A stage block with an `#else`,
or a mismatched guard, stays available as a source block.

A macro that always stands for one number, such as `#define PI 3.14159` or
`#define TAU (PI * 2.0)`, is a value like any other. Its definition has a card.
Drag that card's output, or any card that uses the macro, to an input and the
GLSL says `PI`. This works after the `#define`, and inside a stage block only in
that stage. Change the number in **Inspector → Controls → Number macros**. Tua
does not check the new number against its uses, such as an array length.
Write calculations in parentheses: the canvas cannot connect
`#define SUM 0.2 + 0.3`, because `uv.x * SUM` does not multiply the whole sum.

Other macros that give a value work the same way, such as
`#define MIDDLE vec2(0.5, 0.5)` or `#define EASE(a, b, t) smoothstep(a, b, t)`.
A call to `EASE` is a card with the inputs `a`, `b` and `t`. Connect its output,
and each input that the macro uses exactly once. `#define SQUARE(v) ((v) * (v))`
uses `v` twice, so a wire would calculate its expression twice: edit that input's
number on the card, or change the expression in GLSL.

A macro can have a different definition in each branch of an `#if`. One that
only chooses a precision, such as `#define PRECISION highp`, reads like the word
it stands for. A macro that calls one of the shader's own functions, or reads a
local, is a call that you change in GLSL. The rest of the shader still connects.

Other `#if` and `#ifdef` blocks stay exactly as written. You can connect the
statements before, after and inside them:

```glsl
float shade = uv.x * 0.5;
#ifdef GLOW
    shade = shade + glow * 0.25;
#endif
return vec4(uv, 0.375, shade);
```

A wire cannot leave its block, because the value may not exist outside it. Nor
can a wire reuse the first value of `shade` after the block, which may have
changed it. Cards that the preview leaves out are dashed and dimmed. Select one
to see which line is off, then turn its name on in
[Preview → Defines](workspace.md#preview-panel). Turning it on changes the
preview only. Presets, subgraph commands and reusable functions need a shader
without these blocks.

Some shaders keep their connections in GLSL. Their macros do more than give a
value, such as `#define TURN(p, a) p *= a;`, or an `#if` splits one statement or
chooses between two versions of `effect()`. Both stages, their wires and
previews stay visible. Select a card to see which line is the reason. A `#`
inside a comment has no effect. Number fields and color pickers still work.
Shaders with `#include`, or that redefine a stage or type name, show source
blocks instead.
[Keep one `position()`](workspace.md#shaders-with-several-versions-of-position)
to preview its values.

When both stages have typed sockets, the canvas groups them into **Vertex**
and **Pixel** regions. Follow **Vertex Position** and **Pixel Color** to
the outputs. Choose **Focus** on a region to work inside one function, then
**Both stages** to return. The arrow on a heading folds that stage in this
view. These actions leave the document and saved layout alone.

To see a `position()` value or the shape it makes, use the eye buttons described
in [See what the vertex stage does](workspace.md#see-what-the-vertex-stage-does).

## Inspect varyings

Open **Controls → Varyings** to see which values cross from the vertex
shader to the pixel shader. Click a line number to select the declaration,
write or read in GLSL. To go back, put the caret on that name and run
**Tua: Open Shader Graph**. Both directions follow unsaved changes.

The list includes referenced LÖVE values such as `VaryingColor`. Check
conditional declarations against the active branch. **Other references**
includes uses in helpers whose stage cannot be established unambiguously.

## Pass a vertex value to the pixel shader

[![Pass value review showing a varying declaration, vertex assignment and pixel read replacement](../../assets/shader-graph/graph-stage-review.png)](../../assets/shader-graph/graph-stage-review.png)

*Review the three GLSL changes before applying the cross-stage connection.*

Open [stage-link.glsl](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/stage-link.glsl).
Drag the `vec2` output of `gradient` in Vertex onto the `uv` input of `band`
in Pixel. Review the proposed `meshUV` connection. **Edit connection** lets
you change its name or endpoints. Cancel leaves the document untouched.
A dashed wire shows the interpolated value by name. Tua derives that wire
from the GLSL when it can trace one direct write to the visible reads.
Ambiguous assignments and pinned details stay as separate nodes.

[![Shader Graph with distinct Vertex and Pixel regions and the dashed meshUV varying wire](../../assets/shader-graph/graph-stage-wire.png)](../../assets/shader-graph/graph-stage-wire.png)

*The applied meshUV connection carries the interpolated value from Vertex to Pixel. Click to inspect the stage regions at their original capture size.*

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

### Manage an existing varying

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

### Keyboard connections and new stages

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

## Create and reuse a helper

Tua writes ordinary GLSL helpers before the caller. Identical definitions are
shared. Editing a helper in source turns it into a custom function and leaves
its callers intact. A new node gets a fresh name if necessary. Focus a helper
or switch to Syntax to inspect its implementation.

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

## Extract a helper with multiple results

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
