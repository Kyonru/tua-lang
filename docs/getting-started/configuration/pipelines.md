---
icon: lucide/package
---

# Asset and package pipelines

Configure deterministic importers and custom package outputs for your project.

[← Configuration overview](index.md)

## Asset Pipelines {#asset-pipelines}

`asset_pipelines` configures opt-in standalone importers that run before
`check`, `build`, and `watch`. Each importer is cached by its configuration and
input contents, writes a versioned manifest, and can generate typed `.tua` or
declaration-only `.d.tua` modules under its dedicated source directory.

```toml title="tua.toml"
[[asset_pipelines]]
name = "world-maps"
inputs = ["maps/**/*.ldtk", "tools/import_maps.lua"]
command = ["lua", "tools/import_maps.lua"]
output = "src/generated/world-maps"
version = "1"
```

An asset pipeline may use `builtin = "audio-analysis"` instead of `command`.
The two fields are mutually exclusive. Built-in-specific scalar settings live
under `[asset_pipelines.options]`; see [Audio Systems](../../features/audio/analysis.md#cached-audio-analysis).

See [Asset Pipelines](../../tooling/asset-pipelines/index.md) for field definitions, importer
environment variables, the manifest protocol, diagnostics, caching, watch
behavior, and security guidance.

## Package Pipelines {#package-pipelines}

`package_pipelines` declares named, opt-in commands for custom platform
packages. They run only through `tua package --target custom:<name>` or the
matching editor picker item. See [Packaging Games](../../tooling/packaging.md#custom-package-pipelines)
for the command contract, output location, and example. Replace the default
`package_pipelines = []` line before adding `[[package_pipelines]]` tables.
