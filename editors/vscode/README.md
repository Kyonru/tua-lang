# Tua for VS Code

**Write Luau and build games for stock LÖVE.**

Tua uses the upstream Luau type checker for both `.tua` and `.luau` files and builds readable Lua 5.1-compatible source for LuaJIT and LÖVE 11.x. The extension bundles the matching language server. Open a folder with `tua.toml` to get completion, diagnostics, navigation, and formatting.

[Install from Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=SolenodonteLabs.tua) · [Install from Open VSX](https://open-vsx.org/extension/SolenodonteLabs/tua) · [Download a VSIX](https://github.com/Kyonru/tua-lang/releases) · [Read the quickstart](https://kyonru.github.io/tua-lang/getting-started/quickstart/)

![A Tua game workspace with source editing, run configurations, project files, and asset references](docs/screenshots/workspace.png)

## Make the game, understand the code

| Write | Run | Explore |
| --- | --- | --- |
| Get completion, hover, signatures, diagnostics, and type explanations in Luau source. | Build and launch LÖVE, use hot reload, run Busted tests, or debug with source-mapped breakpoints. | Inspect assets, modules, signals, sprites, state machines, behavior trees, and live game state. |

Standard Luau generics and structural types work across files. Keep ordinary
Lua modules and LÖVE APIs in the same project. You can open the generated Lua
beside its source to see what will run.

Opt-in [localization](https://kyonru.github.io/tua-lang/features/localization/) completes
catalog keys and shows locale coverage. [Typed save contracts](https://kyonru.github.io/tua-lang/features/save-contracts/)
help check persisted game state and recover damaged saves. Both game helpers
are included in generated output only when referenced.

## Start in four steps

1. Install the extension and open your game folder in VS Code.
2. Run **Tua: Initialize Tua Project** from the Command Palette. A fresh project sets `language = "luau"`.
3. Edit `src/main.tua`. The extension uses the same Luau analysis for `.tua` and `.luau` files.
4. With LÖVE 11.x installed, run **Tua: Run LOVE Project**.

A small LÖVE game in Luau:

~~~luau
type Player = { x: number, y: number, speed: number }

local player: Player = { x = 160, y = 120, speed = 90 }

function love.update(dt: number)
  if love.keyboard.isDown("right") then
    player.x += player.speed * dt
  end
end

function love.draw()
  love.graphics.print("Hello from Tua", player.x, player.y)
end
~~~

The extension bundles its server for your platform. A separate CLI is useful for terminal builds, but it is not required for editor features. See [Installation](https://kyonru.github.io/tua-lang/getting-started/installation/) if you prefer a manual VSIX or a custom server.

For coding agents, supported VS Code agents can discover Tua's read-only MCP
tools from the extension. Editor agents can also build, run, debug, and read
bounded run and paused-debug context through Tua's editor tools. Run
**Tua: Set Up Agent Tools** from the Command Palette to register a selected
terminal agent and get a stable path to the bundled CLI. If its CLI is
unavailable, the command copies manual settings. Live debugger
context requires the editor.
Setup does not add `tua` to your shell's `PATH`.

## See your project before you run it

The following views were captured from the extension running in VS Code with
its optional Indigo Carbon theme. The [Starfall example](https://github.com/Kyonru/tua-lang/tree/main/examples/games/starfall)
supplies the game source. Static previews read source without executing the
game; enable experimental previews with `tua.preview.enabled`. The seeded
procedural-map preview runs only its own temporary sample project and never
executes your game.

<details>
<summary><strong>State machine</strong> · Follow states and event routes</summary>

Select a state or transition for details, then open its source. The graph shows the declared `title`, `playing`, and `over` states; it is separate from live runtime inspection.

![Static state-machine graph with play and crash transitions and source-linked details](docs/screenshots/state-machine.png)

</details>

<details>
<summary><strong>Sprite animation</strong> · Check frames without launching LÖVE</summary>

Switch animations, pause playback, step through frames, and inspect the selected rectangle on the sprite sheet.

![Astronaut sprite preview with animation, playback, frame, and sheet controls](docs/screenshots/sprite-animation.png)

</details>

<details>
<summary><strong>Module graph</strong> · Trace why a file is in the build</summary>

Follow imports from the entry module, inspect exports and dependents, and filter unresolved imports or cycles.

![Module dependency graph showing Starfall modules and the selected entry module](docs/screenshots/module-graph.png)

</details>

<details>
<summary><strong>Runtime inspector</strong> · See the state of a running game</summary>

Opt into inspection for a development run to view stores, state machines, signals, entities, and object pools. This screenshot shows a live scene, pool counts, and store values.

![Live runtime inspector showing scene state, object-pool counts, and player store values](docs/screenshots/runtime-inspector.png)

</details>

Behavior trees also have a source-linked static tree preview. Asset, SignalBus,
ECS, object-pool, audio, and localization explorers help reveal relationships
that are otherwise spread across game files.

## Editing Luau

When you call a method on an imported typed object, completion shows its members and
signature help shows the expected arguments. Hover shows the inferred type. If
a value unexpectedly resolves to `any`, run **Tua: Explain Type / Why Is This
Any?** to trace where that information was lost.

Diagnostics and quick fixes appear beside the code. You can organize imports
and apply source fixes where Tua can verify the edit. LÖVE
callbacks have snippets and signature checks; API calls have parameter
documentation. The [LÖVE 11.5 reference](https://kyonru.github.io/tua-lang/tooling/lsp/#love-authoring)
is also available offline from the Command Palette.

To inspect what will run, use **Tua: Open Generated Lua Beside Tua** and jump
between source and output. Tua also provides formatting and semantic
highlighting. [Format on save](https://kyonru.github.io/tua-lang/tooling/formatter/)
can be enabled in VS Code settings. Normal completion works by default; inline
suggestions and the local Ollama fallback are separate opt-in features.

## Run, test, and inspect

| Task | In VS Code |
| --- | --- |
| Play or rebuild | Choose a named Run configuration, then use Run, Stop, Restart, or Hot reload. Use **Tua: Show Run Options in Run and Debug** if the Run and Debug section is collapsed. |
| Find game logs | Open **Tua Console** in the bottom panel or click **Game Logs** in the status bar after a run. Filter by level or scope; click a `file.tua:line` label to jump to its source. Use the optional `Log` API for scoped messages. |
| Debug | Choose **Debug Tua LOVE Game** from **Run and Debug → Select and Start Debugging**, or use **Tua: Debug LOVE Project**. Install [Second Local Lua Debugger](https://marketplace.visualstudio.com/items?itemName=ismoh-games.second-local-lua-debugger-vscode) for source-mapped breakpoints and stepping. |
| Test | Discover and run Tua/Busted specs in the Testing view, including file and case runs. Install Busted for the interpreter you use. |
| Layouts | Use **Run with Layout Inspector** for one run. Pick a box, try a temporary width or review a literal edit. **Compare Layouts** runs project-defined viewport and language scenarios. |
| Inspect | Enable the development-only Runtime Inspector, then start a new run. Pause or refresh snapshots without pausing the game. |
| Profile | Select the pulse button in **Run and Debug → Tua LOVE Game**, or run **Tua: Profile LOVE Game**. Open a sampled Tua line or its generated Lua, export a `.cpuprofile` from the results view or **Tua: Export Last LOVE CPU Profile**, or open its approximate CPU timeline in the optional [Flame Chart Visualizer](https://marketplace.visualstudio.com/items?itemName=ms-vscode.vscode-js-profile-flame). |
| Package | Select the package icon in Tua’s Run view, choose a portable `.love`, Windows, macOS, web, or project-defined custom target, then reveal the finished package. |

The **Tua** Activity Bar view groups project files, assets, signals, modules, ECS, pools, audio, run sessions, and project checks. Right-click a Tua file or declaration for relevant previews and source actions.

Use **Tua: Open Shader Graph** on a resolved GLSL path in a Tua or Luau file.
Select a marked card to see stage and validator details. **Copy raw errors**
copies compiler lines separately from **Copy GLSL** in Code Preview. A draft
marked **Repair input** needs a connection or a reset to its default.
Each shader remembers separate pan and zoom settings for each editor
column in the workspace, even without a layout file.
Click the magnifying glass beside **Fit** or press **Cmd/Ctrl+F** to find
existing cards. Try `Wave` in `astronaut.glsl` and press Enter or Shift+Enter
to cycle between the sky and reflection. Click a result to select it,
choose **Source** to open the call, or press Escape to restore the view.
In **Inspector → Node details**, save a custom label and description for a
card. Click its speech bubble to read the note. Find works with both the
custom label and original operation. Save details on a draft before
connecting it to carry them onto the resulting card. Project notes live in
the optional `.tuashader` layout and leave GLSL unchanged.

On a two-stage shader, use **Focus** or the fold arrow on a Vertex or Pixel
heading. Use **Both stages** to return to the complete canvas.
Drag a compatible `float`, `vec2`, `vec3` or `vec4` output from Vertex to a Pixel input.
Review the varying, assignment and replacement before applying them.
The dashed wire shows the varying name. Select it, or choose **Select wire**
in **Controls → Varyings**, to inspect its type, vertex write and pixel uses,
follow either endpoint even when its stage is folded, rename it, change its
producer, replace a single read with a value of exactly the same type, or
confirm removing an unused declaration and write. Equivalent varyings can be reused
for additional pixel consumers. Use **Edit connection** to rename
it before applying, or cancel to keep the original GLSL.
In **Controls → Varyings**, follow a declaration, vertex write or pixel read
to its exact GLSL range. Run **Tua: Open Shader Graph** on the name to return
to that reference, even after an unsaved rename. Choose **Pass value…** to
preview a `float`, `vec2`, `vec3` or `vec4` varying from a straight-line
`position` to one matching input in `effect`. On a pixel-only shader, choose
**Add vertex stage…** (or `vertexOutput` in the palette) to preview adding a
standard `position()` entry before editing it. With a stage wire selected,
**Code Preview** displays the vertex expression, shared declaration and pixel
read labeled as interpolated rather than recomputed per pixel. Apply or undo
all edits together.

Click **Mark output** in an output’s connection menu and use Find to reach
a distant input. Select the input to finish or press Escape to cancel.
**Inspector → Rewire** lets you review port mappings before replacing
an operation, swap compatible inputs or transfer selected consumers to
another output. Source edits share Undo with the GLSL editor.

The default graph shows local names and types on cards. For example,
`float b = cos(y);` appears as **Cosine** with **b · float** above it.
Choose **Start fragment** in an empty shader. Wire **Texture Coords** to
**Subtract Vec2**, set **B** to `0.5 0.39` and name the result `p`. Drag from
the same card to use the vector, **X** or **Y**. Connecting the branch to
**Fragment Output** writes its GLSL. Rename a saved result on the card
or under **Inspector → GLSL variable** to update its reads in one undo step.
For supported externs, **Rename binding…** previews the source changes and
flags game-side calls for manual updates. See `examples/features/src/assets/astronaut.glsl`.
Pixel shader coordinates share a **vec2** card with **X** and **Y** outputs.
Cards, sockets and wires use amber for scalar numbers, green for `vec2`,
blue for `vec3` and purple for `vec4`. Each coordinate component is amber.
Hover a socket to read its type.
Shift-click cards and open **…** to arrange, align or evenly space your selection.
Use **Add labeled frame** to move a group together. Double-click a wire to
bend it, or press **R** on a selected wire to fold it into named endpoints.
Click either name to jump across the graph.
Select a card to highlight its inputs (dashed) and outputs (solid).
Press `[` or `]` to isolate a connection. **Escape** restores all paths.
Choose **Locals** on the card to see unchanged channel assignments, or
**Syntax** to inspect the full declarations and comments.
Press **Shift+A** and drag a named input from **Shader Parameters** onto
a matching input socket or its label. For example, drop `texture_coords`
on **Sample Texture → UV**. If multiple channels fit, choose one. The palette
follows unsaved edits and the focused function. Search by GLSL name, type
or `extern`. Drop on empty canvas to place a card without editing the shader.
Press **Shift+A** and search **LÖVE Inputs** for coordinates, colors, images,
matrices and vertex attributes. Search `resolution` or `love_ScreenSize` to
drag **Screen Size** onto the canvas. Use **Width**, **Height**, **Size**
or the full **Raw** vector without a game-side binding.

Select a node and open **Inspector** to edit its value or GLSL, review
diagnostics and adjust its position. Collapse sections to keep the fields
you use in view. Link icons open the same connection menus as canvas sockets.
Escape resets an unapplied edit. **Reset position** clears only the node's
layout offsets.
Switch to **Controls** and expand **Runtime inputs**, **Local defaults**
or **Textures**. Search by binding name, type, value or line. Choose
**Show uses** on a binding to jump to a specific GLSL read. The panel
keeps your search and scroll position when you return.
Drag the panel divider or use its arrow keys. **Expose as extern** previews
the GLSL and required game binding. **Rename** and **Demote** flag possible
game-side sends for review. Pick a project image to see its binding snippet.
Press **V** to box-select or **H** to pan. Use Shift-click to extend a group,
Alt+Arrow to move it, and the **…** menu to copy, paste or duplicate typed
operations as drafts. Each copy keeps its own editable label and description.
Reconnect any missing inputs before applying the chain.
Delete removes drafts directly. For GLSL, review the proposed fallback before
deleting, cutting or disconnecting. Undo restores the document edit.
Drop **Sine**, **Cosine** or another compatible palette operation onto a
highlighted wire to connect both sides in one undo step. Only the chosen
branch changes. Hover a palette item to see which wire type it accepts.
Drop a palette item on empty canvas to create a draft.

You can also drag an output to empty canvas. Search the compatible nodes
and choose an input, or press **Escape** to cancel. For example, drag
**uv → X** to a blank spot, type `sine` and press **Enter** to add a wired
**Sine** draft. Connect its output to a shader input to apply the branch.

Drag a canvas node by its title onto another highlighted wire to move
the operation there. Check the operation and destination in the label
before releasing. Hold **Alt** (**Option** on macOS) through the drop
to move only the card and keep its connections. Tua reconnects its old branch and keeps literal
settings. Undo once to restore both branches. You can also drag a loose
draft onto a wire this way. Inserting an operation on a draft wire leaves
GLSL unchanged until you connect the chain to the shader.

Drag **Code Preview** from the palette
or by its header onto a wire. Release when the wire highlights to inspect
just that branch. You can also connect a value to **In** to inspect its GLSL,
including draft operations. Wire **Out** onward to pass the same value through.
Removing the preview keeps the connection. With no input it follows selection,
and **P** on a node pins its unsaved GLSL snippet.

See what a shader draws without running the game. **Pixel Color** shows the
finished picture, and the eye on a card shows that card's value. Open the
**Preview** tab to choose a sprite, tint and blend mode, set the values your
game sends, or play `time`. Previews follow unsaved edits and never change the
GLSL. They use WebGL, so check the final result in LÖVE. See
[Preview values and the finished shader](https://github.com/Kyonru/tua-lang/blob/main/docs/features/shader-graph/workspace.md#preview-rendered-values).

Click **Frame branch** on Code Preview to fit the path it inspects. On the
canvas, press **F** to frame the selected path or group. Step with `[` and
`]` first to isolate one connection. **Shift+F** restores the earlier view.

Build typed chains with **Split Vec2**, **Combine2**, **Sample Texture** and
vertex transforms. Click a port or press Enter to find matching connections
and preview explicit bridges. Connect to the shader to apply the chain in
one undo step. Edit numeric arguments on built-in ports and drag a float
extern onto a compatible input. **Syntax** reveals the full declaration tree.
Use the book beside **Sine** in the palette or in the Inspector header to see its typed ports, stages and GLSL in radians. Examples work
offline and leave drafts and shader text untouched.

Browse 36 **Presets** with a GLSL preview. Select a **Texel** node first to
apply a pixel preset to one sample, or drag a ◇ preset from the palette
onto **Texel**. Drop on empty canvas to edit an independent draft. Wire it
to an input to apply it. **Inspector → Preset controls** edits or resets
one instance and lets you select its image inputs. **Open ↗** edits the
shared helper. Preview **Vertex Wave** before appending a vertex stage.
**Replace shader** asks before overwriting unsaved text and uses one undo step. Press **Shift+A** to search the node palette and wrap a
selected float expression. Choose **Create subgraph** to extract a reusable
GLSL helper and **Subgraphs** to navigate functions. Shift-click consecutive
local initializers and choose **… → Extract selection** for typed inputs and
multiple results. Both extraction commands keep saved labels and descriptions
on the nodes inside the helper. Use **Inspector → Edit interface** to preview
changes to the helper and its calls. Each call, port and operation keeps its
own label and description. New linked calls start without a note. Graph edits
to local names, extern names and scalar values keep node details, too.
Detaching keeps the call’s
label and description and gives the private helpers independent copies of
their node details. Follow breadcrumbs back to the exact instance. **Palette → Custom GLSL function** checks a definition
before inserting it. Use VS Code undo and redo
for shader edits in either view. [Shader Graph walkthrough](https://kyonru.github.io/tua-lang/features/shader-graph/#edit-a-shader-in-shader-graph)

## Optional setup

**Tua: Set Up Tua** offers a theme, a layout preset, file-icon choices,
shader-tool checks, inlay-hint settings, and optional companion extensions for
debugging and shader highlighting. The flame hot-reload action is built in.
Opening setup does not install extensions or change settings. The language
features work with your existing VS Code theme and layout.

Indigo Carbon is available offline. Tua installs it only after you run
**Tua: Install or Use Indigo Carbon Theme** and choose **Install Only** or
**Install and Use**. The first option keeps your current theme selected.

Visual previews, runtime inspection, local inline suggestions, and Ollama each
have separate opt-in controls. The extension sends no telemetry or project
source uploads. It requires VS Code 1.94 or newer; running a game requires
LÖVE, and debugging or Busted tests require their respective tools.

## Learn more

- [Quickstart](https://kyonru.github.io/tua-lang/getting-started/quickstart/) · [Luau in Tua](https://kyonru.github.io/tua-lang/luau-and-lua/language/) · [Examples](https://kyonru.github.io/tua-lang/getting-started/examples/)
- [LSP features and settings](https://kyonru.github.io/tua-lang/tooling/lsp/) · [Debugging](https://kyonru.github.io/tua-lang/tooling/debugging/) · [Testing](https://kyonru.github.io/tua-lang/tooling/testing/)
- [Editor reference](docs/editor-reference.md) for named runs, multiplayer, setup, controls, configuration, and detailed preview behavior.
- [Troubleshooting](https://kyonru.github.io/tua-lang/getting-started/troubleshooting/) · [Report an issue](https://github.com/Kyonru/tua-lang/issues)

The screenshots show actual editor views. [Screenshot capture and verification notes](docs/screenshots/README.md) are available for contributors.

### Dialogue file icon

`.tdialogue` files use the dedicated dialogue artwork, with light/dark variants.
Choose **Preferences: File Icon Theme → tua Icons** to use the bundled mapping.
Other file-icon themes can use the language default, but may override or hide it
according to [VS Code’s file-icon rules](https://code.visualstudio.com/api/extension-guides/file-icon-theme#language-default-icons).
