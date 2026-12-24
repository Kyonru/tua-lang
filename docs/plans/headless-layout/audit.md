---
icon: lucide/clipboard-check
---

# F8 · Layout developer experience audit

**23 December 2026 · `feature/f8-layout` · `53dfe71f`**

A developer can position a panel with a few lines of code. The most
difficult part is finding out **why a box has the wrong size** and
getting back to the right declaration to fix it. Prioritize that workflow
before introducing new layout controls.

The [F8 follow-up plan](index.md#developer-experience) tracks
F8.12–F8.19. The [Layout guide](../../features/layout.md) and
[Runtime Inspector guide](../../tooling/debugging/inspector.md#inspect-layouts)
describe what the audited branch supports.

## Assessment

These scores reflect engineering judgment from the workflows below.
They are qualitative and have no participant or timing data behind them.

| Workflow | Score | Main observation |
| --- | --- | --- |
| Position a panel | 9/10 | Rectangles support drawing and hit testing with the same coordinates. |
| Compose a tree | 8/10 | Rows, columns and stacks are easy to combine once the sizing defaults are clear. |
| Adapt to different viewports | 7/10 | Understanding which constraints reset takes extra work. |
| Use autocomplete | 8/10 | The editor suggests unused options in a constructor. |
| Discover inspection | 4/10 | Enabling runtime inspection leaves layouts disabled. |
| Diagnose mistakes | 5/10 | Misspelled keys can build successfully and silently change the result. |
| Inspect live geometry | 7/10 | Picking works for the playground, but some warnings obscure the cause. |
| Iterate visually | 4/10 | Comparing sizes and translations requires repeated game interaction. |
| Move between code and game | 5/10 | Navigation works in one direction and can go stale after an edit. |

## First run and source navigation

The audit used two isolated VS Code development profiles and a temporary
copy of the [layout playground](../../features/layout.md#inspect-a-layout). The
configured run used LÖVE pointer events. Other probes used the CLI,
emitted Lua and LuaJIT with simulated viewport sizes or presentation
offsets. The audit did not measure editor latency or test screen readers.
File and line references below apply to the audited commit.

| After enabling inspection with default settings | After adding Layouts and picking Pine Ridge |
| --- | --- |
| [![The running layout playground shows only Input in a high-contrast VS Code profile.](../assets/layout-first-run.png){ width="285" }](../assets/layout-first-run.png) | [![The selected destination shows its 260 px minimum and the 64 px shortfall.](../assets/layout-configured.png){ width="285" }](../assets/layout-configured.png) |

**Discovery.** The welcome text omits Layouts. The configuration wizard
asks about categories, update interval, store history and dialogue history
before saving. A new run is then required. The native integration test
preselects Layouts, so it skips this path. See
`editors/vscode/package.json:841–883,2734–2743`,
`editors/vscode/src/inspector/view.js:180–206` and
`editors/vscode/scripts/layout-inspector-e2e.js:29`.

**From code to the game.** The definition provider resolved
`tua:/builtins/Layout.box.luau` but the same cursor position returned no
code actions. Declaration tools recognize four other helpers. Instance
matching searches ordinary runtime objects while layout samples live in a
separate tree. Both pieces need attention. See
`editors/vscode/src/editor/declaration-target.js:4–11,27–39` and
`editors/vscode/src/editor/declaration-actions.js:16–31`.

## Inspector findings

### High · Creation site can open the wrong declaration

Pick Pine Ridge with guides off. **Creation site** correctly opens `destination` on line 20. Insert a comment on the first line without saving and click **Creation site** again. VS Code opens `image` on line 20. The selected declaration is now on line 21. This creates a real risk of editing the wrong box.

- Evidence in `editors/vscode/src/inspector/origins.js:62–90` and `editors/vscode/src/inspector/view.js:210–217`. The origin cache tracks the connection and runtime object. The navigation command applies a stored line to the current document.
- The native test at `editors/vscode/scripts/layout-inspector-e2e.js:111` verifies the mapped path. That leaves unsaved edits and moved declarations uncovered.
- Track the build revision alongside the mapped range. Translate unambiguous buffer edits or ask the shared language service to relocate the declaration. If identity is uncertain, say **Source changed since launch** and offer to rerun. Keep the current live sample tied to the running build.
- Verify inserted lines, deleted nodes, two constructors on one line, duplicate factory instances, and a fresh run with updated maps. Never jump silently to a sibling.

### High · The warning can contradict the measurements

The selected destination is explained correctly. Selecting its parent produces **Width +64 px · 0 requested · 368 free**. A fill box with 200 units of content in a 100-unit viewport gives **Width +100 px · 0 requested · 100 free**. A fixed 40-unit height with 50 units of content in a 156-unit viewport gives **Height +10 px · 40 requested · 156 free**. The actual limiting value in that last case is 40.

The parent reservation, preferred size, assigned box and measured content are different quantities. A fill request can start at zero by design. The warning currently substitutes that number for the content requirement.

- Evidence in `editors/vscode/assets/inspector/layout.lua:199–251` and `editors/vscode/src/inspector/layout.js:33–56`. The headless report already knows mode and weight in `vendor/runtime/tualayout.lua:1458–1467`. The editor computes some of the same facts independently.
- The native test at `editors/vscode/scripts/layout-inspector-e2e.js:105–111` covers the child's minimum only.
- Share a small read-only calculation for selected-node facts. Send required size, assigned size, mode, effective limit and local excess. Separate a child's failure from the parent's own overflow. Keep inspection bounded and avoid calling `arrange` or generating a full `Layout.inspect` report per sample.
- Verify parent, child, padding, fixed, fit, capped fill, weighted siblings and exact fractional fits. A positive warning must have a readable cause.

**Proposed inspector readout**

```text
card / destination                            Open source
Width short by 64 px
Minimum 260 px                         Available 196 px

Card width                                          368
  less horizontal padding                            32
  less image                                        124
  less gap                                           16
Remaining                                           196

Card needs 432 px to fit this row.
[Select card]   [Show spacing]   [More details]
```

That specific calculation is valid for the fixed sibling and single gap in this row. For a weighted row, show how the remainder was split. When the cause is content, show the measured content size.

### Medium · Scroll range looks like a layout failure

In the inventory's 1024 × 660 default viewport the virtual grid has 7 columns, 1,429 rows, a 648 × 510 viewport and a scroll range of 136,664. The inspector sends `count = 0` because there are no retained child nodes. The grid, catalogue and root all report a failed fit. The row renderer labels them all **overflow**. The game is functioning as designed.

- Evidence in `examples/framework/inventory/src/main.tua:18–40,81–88`, `editors/vscode/assets/inspector/layout.lua:275–286` and `editors/vscode/src/inspector/layout.js:85–93`. The intentional overflow contract is explicit in `examples/framework/moonpost/tests/board.lua:33–40`.
- The gameplay tests check scrolling. They do not verify the explanation shown in the editor.
- Preserve the current `arrange` result. Expose virtual item count separately from retained child count. Show the scroll extent and distinguish local from descendant overflow. Let the game optionally supply the actual scroll offset and intent. Only label scroll as intentional when provided. Never allocate a row per virtual item.
- Verify a healthy 10,000-item grid, a grid too narrow for one cell and an unrelated overflowing footer. Both real defects must remain visible.

### Medium · Busy details hide the next action

Picking a node adds about a dozen rows before **Creation site**. The row
already has a source action. Keep it visible, put the limiting constraint
first and group the other details. Show **On screen** when the presented
rectangle differs from the layout target. Keep counters available on demand.
See `editors/vscode/src/inspector/layout.js:27–61` and
`editors/vscode/src/inspector/view.js:40–46`.

### Medium · A translated menu needs presentation data

With Moonpost's menu translated up 100 px in a LuaJIT probe, picking the
drawn center of Resume selected its parent. The game offsets its drawing
and input. The inspector works in window coordinates and needs the
[presented rectangles](../../tooling/debugging/inspector.md#match-a-moving-or-clipped-box)
to follow that motion. Demonstrate this in the example, then check two
animation offsets and a clipped button. See
`examples/framework/moonpost/src/main.tua:71–85,131–142,293–311` and
`editors/vscode/assets/inspector/layout.lua:339–368`.

## Creating and updating layouts

Keep the direct rectangle API for a single panel. Use a retained tree
when siblings compete for space. The [toolbar example](../../features/layout.md#arrange-a-toolbar)
already shows the pattern. Lead the guide with that choice and a runnable
HUD, then link to measurement, inspection and virtualized input.

### What the checker catches

| Probe | Observed result | Proposed feedback |
| --- | --- | --- |
| `Layout.box({ widht = 160 })` | Filled a 300-unit viewport | Suggest `width`. |
| `Layout.row({ spacing = 16 })` | Ignored spacing | Suggest `gap`. |
| `Layout.box({ align = "left" })` | Ignored alignment | Explain group alignment and child anchoring. |
| `Layout.row({ align = "middle" })` | Type error at the call site | Keep the existing diagnostic. |
| `Layout.fill(0)` | Failed at runtime | Require a positive literal weight. |
| Fixed width 160 with minimum 240 | Failed at runtime | Show the conflicting values together. |
| Grid with both count and children | Failed at runtime | Explain virtual and retained grids. |

The CLI tests already exercise invalid types. Add focused checks for
direct literals on confirmed built-ins. Preserve open shared option tables,
dynamic values, local shadows and project replacements. Keep runtime guards
for values that static analysis cannot prove. See
`vendor/runtime/tualayout.contract.d.luau:51–70,123–147` and
`vendor/runtime/tualayout.lua:319–340,381–402,434–460`.

### Show the consequences of an edit

In a 300 × 90 parent, calling `setConstraints({ width = 125 })` on a
120 × 40 box produced a 125 × 90 box. This follows the
[replacement rules](../../features/layout.md#reuse-unchanged-layouts). Omitted axes
return to fill. Show that consequence in hover help before expanding the API.

A future hover for `Layout.fit` could explain that it sizes an axis to
content and that wrapped text gets its height after the width is resolved.
Include `Layout.box({ height = Layout.fit })` and links to fill and fixed
sizing. Offer snippets for a responsive HUD, centered panel, measured text,
scrollable grid, dialogue choices, card hand and conditional overlay.

## Design references

| Reference | Practice worth borrowing |
| --- | --- |
| [libGDX Scene2D Table](https://libgdx.com/wiki/graphics/2d/scene2d/table) | Separate guides for table, cell and widget. Show the parent slot, assigned box and inner bounds on demand. |
| [Clay](https://github.com/nicbarker/clay) | A direct debug toggle and identifiable elements. Use source-derived names first and allow an optional debug label for repeated instances. |
| [Flutter Inspector](https://docs.flutter.dev/tools/devtools/inspector) | Visualize the active axis, constraints and overflow together. Offer temporary changes only when the developer can tell how to reset them. |
| [Godot remote scene tree](https://docs.godotengine.org/en/stable/tutorials/scripting/debug/overview_of_debugging_tools.html#remote-in-scene-dock) | Make the difference between authored state and the running instance explicit. |
| [Unity UI Toolkit Debugger](https://docs.unity3d.com/6000.0/Documentation/Manual/UIE-ui-debugger.html) | Keep hierarchy and property inspection distinct. Live overrides disappear when the UI regenerates. |
| [Jetpack Compose previews](https://developer.android.com/develop/ui/compose/tooling/previews) | Compare screen sizes, font scales and locales without navigating the game for each combination. |

## What to preserve

Games own drawing, input, fonts and animation. Keep ordinary Lua and manual
positioning available. Avoid a second layout engine in the editor, mandatory
widgets, custom markup and release-build instrumentation. Static assistance
must never execute the project. Measured previews require an explicit
development run.

The [proposed milestones](index.md#developer-experience) include
acceptance checks for these recommendations. Keep the existing Linux
replays and inspector integration in `.github/workflows/ci.yml:140–153`.
