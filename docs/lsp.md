---
icon: lucide/server
---

# Language Server

Tua's language server provides compiler-backed Luau editing for `.tua` and
`.luau` files. The VS Code language mode is labeled **Tua** for both suffixes.
Diagnostics, completion, hover, navigation, refactors, formatting, and
static project inspectors read the same semantic analysis used by `tua check` and `tua build`.
The optional [live Runtime Inspector](debugging/inspector.md#live-runtime-inspector) uses a
separate development-only connection to the running game; it is not an LSP query.
[Layout inspection](debugging/inspector.md#inspect-layouts) offers **Run with Layout Inspector** and **Inspect in running game** for checked local constructors. It lets you pick
a node in the game, read its constraints and open its creation site.
[Layout Properties](debugging/inspector.md#layout-properties) shows its box
model, previews changes and offers a diff for eligible numeric literals.
Opted-in stores can show [causal traces](debugging/inspector.md#causal-traces-in-the-runtime-inspector)
grouped by root and parent with suppression reasons and stat provenance.

!!! tip "Use the VS Code extension"
    The recommended setup is the [Tua VS Code extension](installation.md).
    Published packages include the matching server binary and start it
    automatically, so a separate CLI installation is not required.

!!! info "Everything runs locally"
    The server and extension send no source code or completion-learning data
    off your machine. Completion is computed locally, and the
    model-integration setting does not enable any network-backed provider.
    Model-based inline completion is opt-in and uses a model running on your
    own machine through [Ollama](lsp/inline-completion.md#local-ollama-inline-completion).

## Find a feature

| I want to… | Read next |
| --- | --- |
| Understand a type, completion result or signature | [Completion and type information](lsp/completion.md) |
| Fix diagnostics, navigate or rename code | [Editing and navigation](lsp/editing.md) |
| Use inline suggestions or a local Ollama model | [Inline completion](lsp/inline-completion.md) |
| Inspect assets, game declarations and generated Lua | [Game and project tools](lsp/game-tools.md) |
| Author dialogue, configure typed document settings and inspect the flow | [Dialogue editor](dialogue/editor.md) |
| Edit shaders and check uniform sends | [Shader editing and validation](lsp/shaders.md) · [Shader Graph](shader-graph/index.md) |
| Find a VS Code command or setting | [Commands and settings](lsp/settings.md) |
| Connect a different editor or inspect custom requests | [LSP protocol reference](lsp/protocol.md) |
| Fix a problem with the server | [Troubleshooting](#troubleshooting) |

## Troubleshooting

Start with the [Troubleshooting guide](troubleshooting.md) for missing or slow
suggestions, formatting, module resolution, and runtime problems. The steps
below focus on language-server setup.

1. Open the folder containing `tua.toml`, then confirm the file's language mode
   is **Tua**.
2. Check the Tua language status item for server state, path, version, and
   workspace.
3. Run **Tua: Focus Output** for startup, build, protocol, and runtime messages.
4. Run **Tua: Explain Type / Why Is This Any?** when completion disappears
   because a value became dynamic.
5. Run **Tua: Show Language Server Health** when requests feel stale or slow.
   Its summary identifies failed workspace analysis, a queued snapshot, or the
   highest sampled request p95. These are server measurements; they do not
   include the time for VS Code to paint a suggestion menu. Reload the view
   after a completion or hover request to inspect fresh samples.
6. Use **Tua: Restart Language Server** after changing a development binary.
7. Use **Tua: Select Server** or set `tua.server.path` if the bundled binary is
   unavailable or a local build is required.
8. Use **Tua: Copy Debug Info** before filing an issue.

Set `tua.trace.server` to `messages` or `verbose` for protocol traces and
`tua.log.verbosity` to `debug` or `trace` for server diagnostics. Avoid leaving
verbose tracing enabled during normal use because the output is intentionally
high volume.

If generated Lua cannot be opened, inspect **Tua: Focus Output** for build
diagnostics. If sprite preview is unavailable, enable `tua.preview.enabled`;
ordinary sprite diagnostics and completion do not depend on the preview
setting.


## Section links

Find a specific section or follow an older bookmark.

??? info "Editing and navigation"

    - <span id="everyday-editing"></span>[Everyday Editing](lsp/editing.md#everyday-editing)
    - <span id="diagnostics-and-incomplete-code"></span>[Diagnostics And Incomplete Code](lsp/editing.md#diagnostics-and-incomplete-code)
    - <span id="navigation-and-symbols"></span>[Navigation And Symbols](lsp/editing.md#navigation-and-symbols)
    - <span id="formatting"></span>[Formatting](lsp/editing.md#formatting)
    - <span id="refactors-and-code-actions"></span>[Refactors And Code Actions](lsp/editing.md#refactors-and-code-actions)
    - <span id="editing-tuatoml"></span>[Editing `tua.toml`](lsp/editing.md#editing-tuatoml)

??? info "Completion and type information"

    - <span id="completion-hover-and-signature-help"></span>[Completion, Hover, And Signature Help](lsp/completion.md#completion-hover-and-signature-help)
    - <span id="inlay-hints-and-highlighting"></span>[Inlay Hints And Highlighting](lsp/completion.md#inlay-hints-and-highlighting)

??? info "Inline completion"

    - <span id="deterministic-local-inline-completion"></span>[Deterministic Local Inline Completion](lsp/inline-completion.md#deterministic-local-inline-completion)
    - <span id="local-ollama-inline-completion"></span>[Local Ollama Inline Completion](lsp/inline-completion.md#local-ollama-inline-completion)

??? info "Game and project tools"

    - <span id="love-and-project-tools"></span>[LOVE And Project Tools](lsp/game-tools.md#love-and-project-tools)
    - <span id="love-authoring"></span>[LOVE Authoring](lsp/game-tools.md#love-authoring)
    - <span id="assets-and-sprites"></span>[Assets And Sprites](lsp/game-tools.md#assets-and-sprites)
    - <span id="project-explorers"></span>[Project Explorers](lsp/game-tools.md#project-explorers)
    - <span id="generated-lua-and-running-love"></span>[Generated Lua And Running LOVE](lsp/game-tools.md#generated-lua-and-running-love)
    - <span id="dialogue-scripts"></span>[Dialogue scripts](lsp/game-tools.md#dialogue-scripts)

??? info "Shader editing and validation"

    - <span id="shader-graph"></span>[Shader Graph](lsp/shaders.md#shader-graph)
    - <span id="shader-uniform-editing"></span>[Shader uniform editing](lsp/shaders.md#shader-uniform-editing)
    - <span id="shader-compilation-diagnostics"></span>[Shader compilation diagnostics](lsp/shaders.md#shader-compilation-diagnostics)
    - <span id="optional-shader-editor-setup"></span>[Optional shader editor setup](lsp/shaders.md#optional-shader-editor-setup)

??? info "Commands and settings"

    - <span id="vs-code-commands"></span>[VS Code Commands](lsp/settings.md#vs-code-commands)
    - <span id="settings"></span>[Settings](lsp/settings.md#settings)

??? info "LSP protocol reference"

    - <span id="other-lsp-clients"></span>[Other LSP Clients](lsp/protocol.md#other-lsp-clients)
    - <span id="standard-protocol-surface"></span>[Standard Protocol Surface](lsp/protocol.md#standard-protocol-surface)
    - <span id="tua-extension-requests"></span>[Tua Extension Requests](lsp/protocol.md#tua-extension-requests)

[Compare Layouts](debugging/inspector.md#compare-responsive-layouts) runs explicit development scenarios in LÖVE. Static editor queries never launch them.
