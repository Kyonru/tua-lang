---
icon: lucide/code-2
---

# Shader Graph directives plan

**Done on 2026-12-19.** 91 of the 104 local test shaders with directives now
connect on the canvas. This plan follows the
[preview plan](shader-graph-preview.md) and makes those connections editable,
except where Tua cannot show that an edit is safe.

Start with one interaction. Put `#define PI 3.14159` at the top of
`examples/features/src/assets/wave.glsl` and use `PI` in the wave. Drag **Sine**
onto a wire. It connects as it does without the `#define`, the directive line
stays exactly as written, and one undo restores the file.

## What real shaders need

The local set of 304 public LÖVE shaders has 104 whose connections are
read-only. Each row counts a shader at the last step it needs. **Inputs** are
the connections the canvas could edit after that step.

| Step | Shaders | Compile in LÖVE | Inputs | Running total of shaders |
| --- | ---: | ---: | ---: | ---: |
| A `#` inside a comment, with no directive | 4 | 4 | 538 | 4 |
| Stage blocks with helpers, externs or varyings | 25 | 24 | 953 | 29 |
| Number macros such as `PI` | 35 | 31 | 5,218 | 64 |
| Other value macros, such as `vec2(0.5, 0.5)` | 7 | 6 | 1,496 | 71 |
| Function macros | 3 | 3 | 448 | 74 |
| `#if` and `#ifdef` on anything but a stage | 23 | 16 | 4,678 | 97 |
| Includes and template directives | 5 | 0 | — | 102 |
| `#extension` and unsupported languages | 2 | 0 | — | 104 |

The first three steps open 64 shaders and half of the inputs. In the 23 shaders
with conditions, 90% of the expression inputs sit outside the conditional
blocks, so most of each shader can open without editing inside a block.

### A trial with the lock removed

A throwaway build allowed edits in all 104 shaders and made 4,092 of them:
insert, connect, disconnect, remove, move, share a value and rename. In the
shaders that LÖVE compiles, all 3,427 edited files still compiled. The 415
renames and shared values that were drawn left every pixel unchanged.

Small shaders written to break it then found three unsafe edits:

| Trap | What happens |
| --- | --- |
| A macro uses a local: `#define GLOW (base * 2.0)` | Renaming or removing `base` breaks the shader. The canvas does not show that use. |
| A macro replaces a built-in: `#define sin(x) ((x) * 0.1)` | Inserting **Sine** compiles, but calculates something else. |
| An `extern` declared inside `#ifdef VERTEX` | The canvas lets you connect it in the pixel stage, where it does not exist. |

The second trap shows why compiling is not enough as a check. The trial only
compiled the branches that were switched on, and sampled up to ten edits of
each kind per shader.

## How an edit stays safe

Do not try every combination of macros: ten `#ifdef` names already give 1,024.
Use rules that hold in every combination instead.

1. **Directive lines never change.** An edit may add or replace statements
   between directives. The list of directives, including their order and text,
   is identical before and after.
2. **Reserved names.** Collect every macro name and every name a macro body
   uses. An edit cannot introduce a macro name as a function, local or
   operation. It cannot rename, remove or redeclare a name that a macro body
   uses.
3. **A macro keeps its definition.** Text that uses a macro cannot move across
   a `#define` or `#undef` of that macro.
4. **A connection stays in its region.** The output must exist wherever the
   input does. A value from inside a conditional block cannot leave it, and a
   stage's declarations stay in that stage.
5. **Unknown means no.** A macro that assigns a value, ends a statement, or
   changes a type stays a source block. So does everything inside `#else`
   branches that declare the same name.

Apply the rules in one place, after an action has built its patch and before it
leaves `shader_graph_edit`. Every present and future action then gets the same
check. When an edit is refused, say which directive is responsible and its
line, not only that the shader is read-only.

Number fields, color pickers and the Preview tab's fix buttons already work in
these shaders and stay as they are.

## Milestones

### M15A · Rules first

- [x] Replace the whole-shader `plain` flag with the directive that keeps the
  shader locked. `directives.rs` holds the regions, macro definitions and
  reserved names. The display and edit graphs still share one resolver and the
  same node IDs.
- [x] Add one check that every planned edit passes through, with tests for the
  three traps, a macro redefined halfway, a conditional `extern`, a function
  defined in both branches, a macro that assigns, and a continued (`\`)
  definition. Text the author types and **Inline Macro**, which compares tokens,
  are exempt.
- [x] Ignore `#` inside comments. This opened 4 shaders.
- [x] Send the line, directive and reason in `sourceWires`, and show them in the
  inspector. A refused edit also names its directive and line.

Verified on 2026-12-19 by `directives::tests`,
`shader_graph_names_the_directive_that_keeps_connections_in_glsl` and
`SHADER_PREVIEW_DIRECTIVES`. Across the 197 local shaders that were already
editable, all 6,964 sampled edits and 109,046 refusals are the same as before.
With the lock removed, the check refused edits for a directive in 3 of the 104
shaders, all because of macros that contain statements. The 3,835 edits it
allowed in shaders that LÖVE compiles still compile.

### M15B · Stage blocks

- [x] Allow helpers, externs, varyings and constants inside `#ifdef VERTEX` and
  `#ifdef PIXEL` for editing, as the display already does. Each stage can
  declare the same extern or varying, and one stage can have several blocks.
- [x] Keep each stage's declarations out of the other stage. The canvas does not
  offer them there, and the shared check refuses them. It also refuses a name
  that some version of the shader already declares.

Verified on 2026-12-19 by `directives::tests` and `SHADER_STAGE_BLOCKS`. 28
shaders are open in total. The 29th does not parse on its own. The 774 sampled
edits in the 24 new ones all compile in LÖVE. Edits in the shaders that were
already open are unchanged, and no preview was lost. A value whose type is known
only from its declaration now has a preview in every shader, which adds 314.
Presets and the subgraph commands still need a shader without stage blocks.

### M15C · Number macros

- [x] Edit connections beside macros that always stand for one number, including
  `(2.0 * 3.14)` and a macro built from other number macros.
- [x] Let a number macro be a source: drag `PI` to an input and the GLSL says
  `PI`. Its `#define` is one card with an output, so an unused macro connects too.
- [x] Treat a body such as `0.2 + 0.3`, without parentheses, as a source block.
  In `uv.x * SUM` it does not mean what the card would show.
- [x] Extend **Controls** to list number macros and edit their value. Whole
  numbers stay whole. Calculations are edited in GLSL.

Verified on 2026-12-19 by `directives::tests` and `SHADER_NUMBER_MACROS`. 63
shaders are open in total. A macro that shares its name with a field, function,
declaration or LÖVE value still locks the shader, and so does a second
definition. Edits in the 225 shaders that were already open are unchanged, and
no preview was lost.

The 35 new ones took 2,032 sampled edits, including macro wires and new macro
values. Of the 1,774 in shaders that LÖVE compiles, 1,773 still compile. The
other one set an array length below an index the shader reads. The 170 edits
that should keep the picture did.

Stop here and try it before continuing.

### M15D · Other macros

- [x] Show value and function macros as cards with the type they produce, and
  connect their outputs.
- [x] Connect the arguments of a function macro only when its body uses each one
  exactly once. Otherwise an expression would run twice or not at all.
- [x] Keep macros that assign or end a statement read-only, with the reason.
- [x] Keep a shader read-only when a macro is written to like a variable. M15E
  later opened shaders whose macros read a local or call the shader's own
  functions: each use stays a call that only the GLSL changes.

Verified on 2026-12-19 by `directives::tests` and `SHADER_OTHER_MACROS`. 72
shaders are open in total. The tenth shader in this group assigns inside its
macro. Edits in the shaders that were already open are unchanged, and no preview
was lost. Of the 471 sampled edits in the 9 new ones, 412 are in shaders that
LÖVE compiles, and all 412 still compile. The 31 that should keep the picture did.

Conversions such as `float(steps)` or `mat3(a, b, c)` no longer stop the other
connections in their statement. This applies to every shader, also without
directives. It adds 1,169 sampled edits. All 1,117 in shaders that LÖVE compiles
still compile.

### M15E · Conditions

- [x] Edit statements outside conditional blocks. A value that a block may
  change follows the existing "may have changed" rule.
- [x] Recognize macros that only choose a precision, such as `highp` or
  `mediump`, in every definition. 11 of the 23 shaders use one.
- [x] Mark cards whose block is switched off by the Preview tab's define set.
- [x] Decide from use whether to allow edits inside a block. **Yes.** In the 5
  new shaders that have such blocks, they hold 239 of the 406 inputs. A wire
  stays in its branch.
- [x] Allow one definition of a macro in each branch, and ignore macros that
  nothing uses.

Verified on 2026-12-19 by `directives::tests`, `SHADER_CONDITIONS` and the
extension's unit tests. 91 shaders are open in total, 6 fewer than planned. The
other 13 use includes, templates, `#extension`, macros that assign or end a
statement, or GLSL that Tua cannot parse. Every sampled edit in the shaders that
were already open is unchanged, and no preview was lost. Of the 1,202 new sampled
edits, 960 are in shaders that LÖVE compiles, and all 960 still compile. The 67
that should keep the picture did.

The same edits were compiled again with one `#ifdef` name switched at a time.
That gave 2,039 files. The unedited shader compiles in 751 of those cases, and
every edited one does too.

### M15F · Qualify

- [x] Repeat the trial as a local script and record totals only. Every edited
  shader that compiled before must still compile, and edits that should not
  change the picture must not change a pixel.
- [x] Draw edited fixtures in stock LÖVE with every `#ifdef` name on and off, so
  the branches this trial skipped are covered.
- [x] Keep the `shader-typing` p95 within its current limit, and answer an edit
  within 50 ms on the 1,000-node fixture with ten macros added.
- [x] Run the suites against the installed extension, then update
  [Edit guarded stages](../shader-graph/stages.md#edit-guarded-stages),
  [LSP](../lsp/shaders.md) and the changelog.

Verified on 2026-12-19:

- **Trial.** 10,982 sampled edits in 288 shaders. The unedited shader compiles in
  LÖVE for 9,700 of them, and every edited one does too. All 668 that should keep
  the picture did. With one `#ifdef` name switched at a time, the same holds for
  751 compiled edits and 30 pictures.
- **Fixtures.** `edits_compile_in_love_with_every_name_on_and_off` makes every
  kind of edit in two small shaders. All 1,064 results compile in all four
  configurations, and 20 pictures that should stay the same do.
- **Typing.** On the 1,000-node fixture with ten macros (`TUA_TYPING_MACROS=10`),
  the p95 was 112–117 ms in the first split and 121–125 ms in the second over
  three runs. Before M15 it was 108–117 and 116–122. The medians are about
  5 ms higher. Without macros they stay within 3 ms. The limits measured for
  [M14H](shader-graph-preview.md#m14h-qualify) are 127 and 135.
- **Edits.** The language server answers 95% of inserts and disconnects within
  11 ms on that fixture. One of the 486 took 78 ms.
- **Installed extension.** The 11 shader suites pass from the packaged VSIX.

## Left out

- **Includes and template directives.** `#import`, custom include lines and
  similar text are filled in by a game at run time. None of the five shaders
  compiles on its own.
- **Editing directives from the canvas.** Adding or removing a `#define`, or
  moving a card into an `#ifdef`, stays in the text editor. Changing a number
  macro's value is the one exception.
- **`#extension` and languages other than `glsl1` and `glsl3`.** LÖVE 11.5 does
  not compile these shaders.

Use small original shaders as fixtures. The public shaders stay out of the
repository.
