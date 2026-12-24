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
| Change source paths, output or the entry point | [Root options](project.md#root-options) |
| Add types for a Lua library | [Declaration-only type libraries](project.md#declaration-only-type-libraries) |
| Choose generated annotations or formatting | [Emit](project.md#emit) · [Format](project.md#format) |
| Generate assets or customize packaging | [Asset and package pipelines](pipelines.md) |
| Configure runtime helpers or LuaJIT guidance | [Runtime and game settings](runtime.md) |
| Change translation catalogs and locale defaults | [Localization](../../features/localization.md) |
| Set diagnostic rules or severity | [Diagnostics and severity](diagnostics.md) |
| Change a VS Code override | [Workspace and editor settings](editor.md) |
| Look up every key and its default | [Complete configuration schema](schema.md) |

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

    - <span id="default-config"></span>[Default Config](project.md#default-config)
    - <span id="root-options"></span>[Root Options](project.md#root-options)
    - <span id="declaration-only-type-libraries"></span>[Declaration-Only Type Libraries](project.md#declaration-only-type-libraries)
    - <span id="emit"></span>[Emit](project.md#emit)
    - <span id="format"></span>[Format](project.md#format)

??? info "Asset and package pipelines"

    - <span id="asset-pipelines"></span>[Asset Pipelines](pipelines.md#asset-pipelines)
    - <span id="package-pipelines"></span>[Package Pipelines](pipelines.md#package-pipelines)

??? info "Runtime and game settings"

    - <span id="luajit-guidance"></span>[LuaJIT Guidance](runtime.md#luajit-guidance)
    - <span id="ecs-domain-support"></span>[ECS Domain Support](runtime.md#ecs-domain-support)
    - <span id="state-store-support"></span>[State Store Support](runtime.md#state-store-support)
    - <span id="object-pool-support"></span>[Object Pool Support](runtime.md#object-pool-support)
    - <span id="input-support"></span>[Input Support](runtime.md#input-support)

??? info "Diagnostics and severity"

    - <span id="diagnostics"></span>[Diagnostics](diagnostics.md#diagnostics)

??? info "Workspace and editor settings"

    - <span id="workspace-resolution"></span>[Workspace Resolution](editor.md#workspace-resolution)
    - <span id="editor-settings"></span>[Editor Settings](editor.md#editor-settings)

??? info "Complete configuration schema"

    - <span id="schema-reference"></span>[Schema Reference](schema.md#schema-reference)
