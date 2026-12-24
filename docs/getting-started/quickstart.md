---
icon: lucide/zap
---

# Quickstart

Create a Luau project in VS Code, build it with Tua, and run the generated Lua
with stock LÖVE. The VS Code extension bundles the Tua language server.

## 1. Initialize A Project

1. Install the [Tua VS Code extension](installation.md#recommended-vs-code-extension).
2. Open a project folder in VS Code.
3. Open the command palette and run **Tua: Initialize Tua Project**.
4. Open `src/main.tua`.

Initialization creates the minimum project structure without overwriting files
that already exist:

```text
tua.toml
.gitignore
src/
src/main.tua
```

For a fresh project, `tua.toml` selects `language = "luau"` and maps typed
`.tua` and `.luau` sources under `src/` to
ordinary `.lua` under `build/`. The default entrypoint is `src/main.tua`,
which builds to `build/main.lua` for LÖVE. Initialization creates or extends
`.gitignore` with Tua's
generated `build/`, `dist/`, and `.tua/` directories while preserving existing
entries.

## 2. Write Luau {#2-write-tua}

Replace `src/main.tua` with this LÖVE program. The `.tua` suffix uses the
same Luau syntax and type checker as `.luau` in this project.

=== "Luau source"

    ```luau
    local x = 80
    local speed = 120

    function love.update(dt: number)
      x += speed * dt
    end

    function love.draw()
      love.graphics.circle("fill", x, 120, 24)
    end
    ```

=== "Generated Lua"

    ```lua
    local x = 80
    local speed = 120

    function love.update(dt)
      x = x + speed * dt
    end

    function love.draw()
      love.graphics.circle("fill", x, 120, 24)
    end
    ```

Luau infers the types of `x` and `speed`, and the `dt` annotation makes the
callback signature explicit. Tua erases the annotation and lowers `+=` to
ordinary Lua. This example runs with stock LÖVE.

## 3. Run The Project

With LÖVE 11.x installed, run **Tua: Run LOVE Project**. The extension builds
the project, launches LÖVE with `build/` as the game folder, and shows runtime
output in the task terminal. Open **Game Logs** in the status bar to see the
same run in the Game Console.

Use **Tua: Stop LOVE Project** to terminate it or **Tua: Restart LOVE Project**
after changes. If LOVE is not found, set
`tua.love.command` to the LOVE executable path in VS Code settings.

To debug instead of only run, use **Tua: Debug LOVE Project**. See
[Debugging](../tooling/debugging/index.md) for debugger installation, source maps, generated-Lua
inspection, and launch guidance.

## 4. Use The Editor

[![Tua's workspace sidebar showing project files, run configurations and assets](../assets/editor/workspace.png)](../assets/editor/workspace.png)

*The Tua workspace in VS Code, with run configurations, project files and asset navigation. Click the screenshot for its original size.*

Normal VS Code editing is the primary Tua workflow. The extension provides
diagnostics, formatting, completion, hover, signature help, navigation,
rename, semantic highlighting, and inlay hints for both typed suffixes,
`.tua` and `.luau`, by default.

These commands are useful immediately:

- **Tua: Open Generated Lua Beside Tua** saves and rebuilds the active source,
  then shows its freshly emitted Lua beside it.
- **Tua: Debug LOVE Project** builds and starts a source-mapped Lua debug
  session for the project.
- **Tua: Explain Type / Why Is This Any?** traces where the selected value's
  type came from or where static information was lost.
- **Tua: Select Inlay Hint Mode** switches between full, compact, type-only,
  parameter-only, and disabled hints.
- **Tua: Open LÖVE API Reference (Offline)** opens the bundled API documentation.
- **Tua: Focus Output** opens server, build, and runtime logs.

To format when saving, add this to your workspace's `.vscode/settings.json`:

```json
{
  "[tua]": {
    "editor.defaultFormatter": "SolenodonteLabs.tua",
    "editor.formatOnSave": true
  }
}
```

The extension uses the `tua` VS Code language ID for both `.tua` and `.luau`.
Merge this block with existing settings. Indentation and wrapping belong in
`[format]` in `tua.toml`; see [Formatter](../tooling/formatter.md). A file with syntax errors
must be corrected before it can be formatted.

Normal completion and hover work without experimental features. Optional
[local inline suggestions](../tooling/lsp/inline-completion.md#deterministic-local-inline-completion) and
[Ollama suggestions](../tooling/lsp/inline-completion.md#local-ollama-inline-completion) have separate opt-in
settings; you can explore them after the basic editing loop works.

## 5. Know The Project Model

- Write Luau under `src/` in `.tua` or `.luau` files. Tua emits both suffixes
  as Lua and copies ordinary `.lua` modules and assets into the build.
- Use normal Lua `require("module")` calls. Tua resolves simple project modules
  for completion, navigation, diagnostics, and exported types.
- Add annotations where they describe a useful contract. Luau infers types
  for unannotated values and checks them against known contracts.
- Edit `tua.toml` to change source/output paths, formatting, diagnostics, LuaJIT
  guidance, or ECS behavior. VS Code completes and validates its settings.

!!! warning "Do not edit generated Lua"
    Treat `build/` as generated output. Make edits in the project's source
    directory so they survive the next build.

## Terminal Commands

If you also install the [standalone Tua CLI](installation.md#standalone-cli-release),
the equivalent terminal workflow is:

```bash
tua check
tua build
tua watch
```

`check` reports diagnostics without emitting Lua (configured asset pipelines
can still generate files), `build` emits Lua, and
`watch` rebuilds when project files change. The server bundled inside the VS
Code extension is used by extension commands but is not added to your shell
`PATH`.

Continue with [Learn Luau with Tua](learn.md), or open the
[configuration reference](configuration/index.md) and
[LÖVE tooling guide](../luau-and-lua/language/index.md#love-focused-layer) when you need
project-specific details.
