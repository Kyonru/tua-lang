---
icon: lucide/gamepad-2
---

# Game and project tools

Explore declared game systems, assets, modules, generated Lua and dialogue without leaving your source.

[← Language Server overview](index.md)

## LOVE And Project Tools {#love-and-project-tools}

### LOVE Authoring {#love-authoring}

The built-in LOVE catalog provides API completion, hover, signatures,
overloads, object return types, enum values, and callback declaration snippets.
LOVE API hover shows the catalog documentation and a wiki link. Go to
definition opens a generated API stub with the same description and a direct
wiki link. VS Code also bundles the LÖVE 11.5 single-page reference; run
**Tua: Open LÖVE API Reference (Offline)** from the Command Palette to read it
without a network connection.

Callbacks are checked against their known signatures while still allowing
unused trailing Lua parameters to be omitted. Close callback-name typos can
offer a rename fix.

Known object methods prefer `:`. Calling one with `.` reports `TL4018` because
the receiver would not be passed as `self`:

=== "Problem"

    ```tua
    local player = image "assets/player.png"
    player.setFilter("nearest")
    ```

=== "Fix"

    ```tua
    local player = image "assets/player.png"
    player:setFilter("nearest")
    ```

Assigning `t.window = nil` or the literal `t.window = false` in `love.conf(t)`
is supported for applications that create their window later. The checker
accepts `false` only as that literal assignment; a boolean variable is not a
valid replacement. The initial window table supports field reads and completion,
including after changing its options. Disabling/replacing it, calling unknown
code or mutating through an alias ends that initial guarantee; guard `t.window`
before subsequent reads. The writable contract stays nullable plus the explicit
literal-false case.

`love.conf(t)` completion includes known window and module fields plus literal
choices such as fullscreen modes.

### Assets And Sprites {#assets-and-sprites}

Static asset paths in Tua helpers and supported native LOVE constructors receive
completion, validation, hover metadata, definition, references, and rename.
Path completion works inside an existing string and can match a partial path
from any directory component, such as `stone_f` for
`assets/tiles/stone_floor.png`. For files under the configured source root,
suggestions use paths relative to that root rather than a `src/` prefix.
Files in the configured build output directory are excluded.

Diagnostics cover missing files, unsupported formats, incompatible loader
types, and filesystem casing mismatches. Image metadata such as PNG dimensions
is shown when it can be read cheaply.

The **Tua Assets** explorer groups indexed files by kind and provides preview,
open, references, rename, and reveal actions. Unused-asset `TL2009` hints are
conservative because dynamically loaded files remain valid.

`spriteSheet({...})` receives nested configuration completion and shared
validation for image paths, grid geometry, frame ranges, durations, and loop
callbacks. Static sheets also complete exact runtime animation, marker, and
child names. The inspector carries ordered multi-row ranges, nonuniform frame
durations, registration origins, trim/source metadata, markers, and child
descriptors from the same compiler model. Set `tua.preview.enabled` to use the experimental
**Tua: Preview Sprite Animations** webview.

Run **Tua: Preview State Machine** to inspect declared states and routes;
see [State Machines](../../features/state-machines.md#preview-the-graph) for controls and
runtime overlays. Sprite sheets and state machines also link to previews
from hover.

Asset-path hovers open the resolved asset or reveal it in the Explorer. Images
and audio use VS Code's viewers; fonts open a Tua sample with editable text,
common sizes, and glyphs. Reopen a font to refresh it after editing. The sample
uses the editor renderer, so check final appearance in LÖVE.

These links appear only on recognized asset paths. The Assets view reports
inventory refresh progress and errors.

### Project Explorers {#project-explorers}

[![Module Graph showing main.tua's direct project dependencies and selected-module summary](../../assets/editor/module-graph.png)](../../assets/editor/module-graph.png)

*The Module Graph displays compiler-resolved relationships and the selected module's dependencies. Click the screenshot for its original size.*

The extension renders project facts returned by compiler-backed requests. It
does not parse Tua or resolve modules and assets independently.

| Tool | Shows |
| --- | --- |
| **Tua Assets** | Assets grouped by kind, metadata, static references, and conservative unused hints |
| **Tua: Show Signal Graph** | Typed events, buses, payloads, listeners, emitters, conflicts, and source navigation |
| **Tua: Show Module Dependency Graph** | Luau and Lua modules, imports, missing or duplicate resolutions, cycles, reverse dependencies, exports, and inclusion paths |
| **Tua: Show ECS Explorer** | Components, schemas, systems, queries, access patterns, and non-diagnostic performance insights |
| **Tua: Show Object Pool Explorer** | Pool declarations, inferred item types, lifecycle calls, and conservative unreleased-acquire insights |
| **Tua: Show Audio Workbench** | Source-linked cues and music scenes, authored settings, asset status, isolated audition, and transition checks |
| **Tua: Preview Sprite Animations** | Resolved sprite frames, timing, loop behavior, and the synchronized source configuration |
| **Tua: Preview State Machine** | Initial state, statically derived states, source-linked event routes, wildcard transitions, and cycles |

The sprite preview refreshes from the synchronized, unsaved source while
visible and catches up when reopened.

The signal, module, ECS, and object-pool views retain their filters and selected
mode when refreshed. ECS and object-pool views reset those choices when opened
for a different source file.

Dialogue, state-machine, module, and signal graphs share canvas navigation.
Drag empty space to pan, use a pinch or Control/Command with the wheel to zoom,
or choose **Fit** to see the whole graph. With the canvas focused, `+` and `-`
change zoom and `0` restores 100%. Graphs retain their viewport on refresh.

Select a module to emphasize its dependencies and dependents. Arrows point
from the importer to the imported module, with warning and error colors for
cycles and unresolved imports. Select an arrow to inspect the importing
module's dependencies or double-click to open the import in source.
Select an event or file in the Signal Graph
to emphasize its related calls, which retain their role colors.

In standard Luau projects the Signal Graph's inserted listeners use the
existing contextual event types without redundant parameter annotations.
Its declaration action is offered only for an exact source-portable checked
payload, including a real typed variadic tail when present.

Module, ECS, object-pool, audio, and asset inventory requests run on the background
lane so completion and document edits remain responsive. Signal, sprite, and
state-machine inspection still use synchronized compiler snapshots rather than
extension-side source scans.

See [Entity Component Systems](../../features/ecs.md) and
[Object Pooling](../../features/object-pooling.md) and [Audio Systems](../../features/audio/index.md) for the corresponding runtime APIs.

### Generated Lua And Running LOVE {#generated-lua-and-running-love}

**Tua: Open Generated Lua Beside Tua** saves the active source, runs
`tua build` with the extension's selected Tua executable from the nearest
project root, and opens or reloads the emitted file beside it. The command uses
the nearest `tua.toml` source, output, and `main` settings. A failed build does
not open stale output, and an already-open generated file with unsaved manual
edits must be saved or discarded before rebuilding.

**Tua: Jump Between Tua and Generated Lua** uses the emitted
`*.lua.map.json` sidecar to move between source and output lines. Current source
maps provide line provenance, so target columns begin at column zero.

**Tua: Run LOVE Project** builds and launches LOVE from the output directory in
a focused, cancellable VS Code task. `print(...)`, stdout, stderr, and mapped
runtime traceback locations appear in its dedicated terminal. **Tua: Stop LOVE
Project** terminates the active run, and **Tua: Restart LOVE Project** replaces
it. The editor title shows Run while idle and Stop while the game is active.
The **Tua Game Console** also captures game output. Starting the **Debug** run
configuration opens VS Code's Debug Console for the debugger session; see
[Debugging](../debugging/index.md).
The `tua` output channel remains reserved for extension and language-server
messages. Configure a non-standard LOVE executable with `tua.love.command`.

**Tua: Run LOVE Project With Hot Reload** runs [`tua dev`](../hot-reload.md) in
a task: the game reloads changed modules each time you save. **Tua: Package
Game...** asks for a `.love`, Windows, macOS, web, or configured custom build and runs
[`tua package`](../packaging.md). Platform builds use the runtime in
`tua.love.windowsRuntime`, `tua.love.macosApp`, or `tua.love.webPlayer`;
when that is empty, the command asks for it and can remember the choice.

**Tua: Debug LOVE Project** provides source-mapped LOVE debugging through an
external Lua adapter. See [Debugging](../debugging/index.md) for setup, runtime behavior,
and launch guidance.

## Dialogue scripts {#dialogue-scripts}

Dialogue scripts also support [flow-target navigation](../../features/dialogue/editor.md#navigate-conversation-flow):
complete local labels and qualified project entries, follow targets, find references
and rename labels or document identities across files without executing project
code. Rename validates the project sources and preserves prose.
Header `@entry label` declarations participate in these queries and suppress false
unreachable-section warnings for host-started sections. Reachability is conservative:
context-dependent routes stay possible. Cross-file text-ID refactors include
configured catalogs and recognized typed localization calls, with unsaved conflict
checks. Workspace `.lua` buffers are synchronized as dependency overlays, including
catalogs and imported modules, without registering Tua completion/formatting providers
for Lua. This keeps dirty dependencies authoritative until close; see [dialogue refactoring](../../features/dialogue/editor.md#rename-a-text-identity).

The extension registers `.tdialogue` with its own syntax highlighting.
Shared character references support completion, hover, definition navigation and
unsaved overlays through the same project analysis as Tua modules. See
[Dialogue](../../features/dialogue/characters-and-audio.md#share-characters-between-scripts) for the import syntax.
Use [Format Document](../../features/dialogue/editor.md#format-a-script) for prose-preserving
whole-script formatting. Flow-label renames update their qualified references in other scripts. Text-ID
renames can update configured catalogs and recognized typed localization calls
as described above. Range and on-type script formatting remain disabled.

The Flow writer uses compiler-validated proposals for document imports,
typed placeholder bindings, line timing, chatter and voice metadata. The step
picker creates dialogue and control sections, while typed payload forms and
JSON editing support host actions and timed notifications. Multi-selection,
compatible copy/paste, selected-entry playtest and identity-linked localization
review share the checked source and project contracts. See
[document settings](../../features/dialogue/editor.md#edit-document-settings) and the
[visual writing workflow](../../features/dialogue/editor.md#write-dialogue-in-flow).

The [Dialogue Project](../../features/dialogue/editor.md#explore-the-dialogue-project) view maps
file groups and their routes, supports search and opens shared typed contracts.
[Playtest Dialogue](../../features/dialogue/editor.md#playtest-the-conversation) runs the
bundled player in an isolated session with mock inputs, actions and timed events.
Preview and Playtest prefill editable JSON from the checked contract and authored
references, with formatting and reset controls.
