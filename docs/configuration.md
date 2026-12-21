---
icon: lucide/settings
---

# Configuration

Put `tua.toml` at the project root and open that folder in your editor. Start
with `tua init` or **Tua: Initialize Tua Project**; change only the settings you
need. Omitted settings use their defaults.

## Start with a minimal project

```toml title="tua.toml"
language = "luau"
source = "src"
out = "build"
main = "main.tua"
target = "love11-luajit"
extension = "tua"
emit_maps = true
```

These are the minimal settings for a LÖVE project. Place authored source and
assets in `src/`, then run `tua check` and `tua build` from the project root.
The output goes to `build/`.

## Change a setting

| I want to… | Read next |
| --- | --- |
| Change source paths, output or the entry point | [Root options](configuration/project.md#root-options) |
| Add types for a Lua library | [Declaration-only type libraries](configuration/project.md#declaration-only-type-libraries) |
| Choose generated annotations or formatting | [Emit](configuration/project.md#emit) · [Format](configuration/project.md#format) |
| Generate assets or customize packaging | [Asset and package pipelines](configuration/pipelines.md) |
| Configure runtime helpers or LuaJIT guidance | [Runtime and game settings](configuration/runtime.md) |
| Change translation catalogs and locale defaults | [Localization](localization.md) |
| Set diagnostic rules or severity | [Diagnostics and severity](configuration/diagnostics.md) |
| Change a VS Code override | [Workspace and editor settings](configuration/editor.md) |
| Look up every key and its default | [Complete configuration schema](configuration/schema.md) |

Shared project behavior belongs in `tua.toml`. Editor-specific behavior such as
a server executable or format-on-save belongs in VS Code settings. Nullable
`tua.*` overrides inherit the project value when set to `null`.

Normal TOML quoting, escapes, multiline arrays, dotted keys, and inline tables
are supported. Unknown sections and keys are rejected with a
nearby-name suggestion when one is unambiguous, and editor diagnostics select
the precise offending key or value range.

The language server attaches to `tua.toml` files in VS Code and provides
schema-backed key completion, section completion, enum/default value
completion, setting hover documentation, and quick fixes for unknown-key
diagnostics that include a suggestion.



## Section links

Find a specific section or follow an older bookmark.

??? info "Project, build and formatting"

    - <span id="default-config"></span>[Default Config](configuration/project.md#default-config)
    - <span id="root-options"></span>[Root Options](configuration/project.md#root-options)
    - <span id="declaration-only-type-libraries"></span>[Declaration-Only Type Libraries](configuration/project.md#declaration-only-type-libraries)
    - <span id="emit"></span>[Emit](configuration/project.md#emit)
    - <span id="format"></span>[Format](configuration/project.md#format)

??? info "Asset and package pipelines"

    - <span id="asset-pipelines"></span>[Asset Pipelines](configuration/pipelines.md#asset-pipelines)
    - <span id="package-pipelines"></span>[Package Pipelines](configuration/pipelines.md#package-pipelines)

??? info "Runtime and game settings"

    - <span id="luajit-guidance"></span>[LuaJIT Guidance](configuration/runtime.md#luajit-guidance)
    - <span id="ecs-domain-support"></span>[ECS Domain Support](configuration/runtime.md#ecs-domain-support)
    - <span id="state-store-support"></span>[State Store Support](configuration/runtime.md#state-store-support)
    - <span id="object-pool-support"></span>[Object Pool Support](configuration/runtime.md#object-pool-support)
    - <span id="input-support"></span>[Input Support](configuration/runtime.md#input-support)

??? info "Diagnostics and severity"

    - <span id="diagnostics"></span>[Diagnostics](configuration/diagnostics.md#diagnostics)

??? info "Workspace and editor settings"

    - <span id="workspace-resolution"></span>[Workspace Resolution](configuration/editor.md#workspace-resolution)
    - <span id="editor-settings"></span>[Editor Settings](configuration/editor.md#editor-settings)

??? info "Complete configuration schema"

    - <span id="schema-reference"></span>[Schema Reference](configuration/schema.md#schema-reference)
