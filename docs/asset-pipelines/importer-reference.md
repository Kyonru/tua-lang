---
icon: lucide/file-cog
---

# Importer protocol and cache

Implement an external importer, declare generated outputs and understand caching, diagnostics and reproducibility.

[← Asset Pipelines overview](../asset-pipelines.md)

## Importer Environment {#importer-environment}

Tua starts the command with these environment variables:

| Variable | Value |
| --- | --- |
| `TUA_ASSET_PIPELINE_NAME` | Configured pipeline name. |
| `TUA_ASSET_PIPELINE_PROJECT_ROOT` | Absolute project root. |
| `TUA_ASSET_PIPELINE_INPUTS` | JSON array of sorted absolute input paths. |
| `TUA_ASSET_PIPELINE_OUTPUT_DIR` | Staging directory where the importer must write generated files. |
| `TUA_ASSET_PIPELINE_MANIFEST` | Path where the importer must write its JSON manifest. |
| `TUA_ASSET_PIPELINE_CACHE_KEY` | Deterministic content key for this invocation. |

Arguments can also use `{project}`, `{output}`, `{manifest}`, and `{cache_key}`.
An argument that is exactly `{inputs}` expands to one argument per input file:

```toml
command = [
  "tools/import-world",
  "--output", "{output}",
  "--manifest", "{manifest}",
  "{inputs}",
]
```

Environment variables are the more robust interface when an importer needs all
of the metadata.

## Manifest Protocol {#manifest-protocol}

The importer must write UTF-8 JSON using manifest version 1:

```json
{
  "version": 1,
  "outputs": [
    "rooms.tua",
    "types.d.tua",
    "images/player.png"
  ],
  "diagnostics": [
    {
      "severity": "warning",
      "message": "animation marker has no matching frame",
      "path": "maps/world.ldtk",
      "line": 1,
      "column": 1
    }
  ]
}
```

Every entry in `outputs` is relative to `TUA_ASSET_PIPELINE_OUTPUT_DIR`. It must
name a regular file written during that invocation. Tua copies those files to
the configured pipeline `output` directory only after validating the complete
manifest.

Diagnostic fields are:

- `severity`: `error`, `warning`, `info`, or `hint`;
- `message`: required user-facing text;
- `path`: optional project-relative source asset;
- `line` and `column`: optional one-based positions, defaulting to 1;
- `end_line` and `end_column`: optional one-based range end;
- `code`: optional numeric Tua diagnostic code; otherwise Tua uses `TL2011`.

Importer diagnostics retain their asset path and range in CLI output. A
non-zero importer exit is always an error; Tua also includes manifest
diagnostics if the failed importer managed to write a valid, size-bounded
manifest. Standard output is discarded. Standard error is drained without an
unbounded memory capture, and diagnostics mark it when only a prefix was kept.

## Typed Generated Modules {#typed-generated-modules}

Generated source joins the normal project source tree before discovery and
analysis. Importers can emit standard Luau source in either typed suffix. For declarations that do not need runtime Lua, expose a
source-owned type record and use an erased type-only require:

```luau title="generated/types.d.luau"
export type Room = {
  name: string,
  spawnX: number,
  spawnY: number,
}
type TypeExports = { Room: Room }

local function declaration(): TypeExports
  error("analysis-only declaration")
end

return declaration()
```

```tua title="src/world.tua"
type Types = typeof(require("./generated/world-maps/types"))
type Room = index<Types, "Room">

local function enter(room: Room)
end
```

Declaration-only `.d.luau` and `.d.tua` files are checked and indexed but
produce no Lua. The require inside `typeof` is erased and never executes the
declaration module. Generated runtime typed files, ordinary `.lua`, images,
audio, and other declared files continue through the regular build pipeline.
This keeps importer-specific schema logic outside the compiler while
preserving completion, hover, navigation and type checking in game code.

## Cache Behavior {#cache-behavior}

Cache entries live under:

```text
.tua/cache/asset-pipelines/<pipeline-name>/<content-key>/
```

The key includes the pipeline protocol, name, configured version, output,
command arguments, sorted input paths, and every input file's bytes. A relative
first command executable is also hashed when it exists as a file.
Adopted built-in generators include their standard Luau output version and
project formatter options in the cache identity. They format typed staging
files with Tua's shared formatter before publishing or fingerprinting them;
plain Lua data and binary assets are unchanged. External importers own the
syntax and formatting of their generated source.

On a cache hit, Tua validates the manifest and every cached output before
materializing them. Corrupt or incomplete entries are discarded and rebuilt.
When a new manifest removes a previously owned output, Tua removes that stale
materialized file. Old content-key directories are retained so switching input
versions can reuse them; cache garbage collection is intentionally left to the
user or CI environment for now.

Do not commit `.tua/cache`. Generated source directories may be ignored or
committed according to the project's reproducibility policy, but Tua will not
overwrite a different, unowned file already present there.

An error diagnostic in an importer manifest fails the check or build and preserves
the previously materialized outputs of that pipeline. Repeating the build with the
same cached error preserves them too. Fix the source input and rebuild to publish
the corrected outputs.

## Command Behavior {#command-behavior}

- `tua check` runs or restores pipelines before checking generated modules.
- `tua build` runs or restores pipelines before discovery, checking, and
  emission.
- `tua watch` watches pipeline input roots in addition to source and declaration
  roots. An input content change reruns the pipeline and starts a fresh warm
  build session over the new generated files.
- `tua lint` does not execute external tools.
- Language server, API and MCP analysis requests never execute importers. They
  index generated files already materialized by explicit `check`, `build` or
  `watch` commands; editor file watching observes subsequent changes.

## Security And Reproducibility {#security-and-reproducibility}

An asset pipeline command is arbitrary local code with the same permissions as
Tua. Only enable commands from a project you trust. Tua constrains where declared
outputs are materialized and terminates an external importer at its configured
deadline, but it cannot sandbox the importer process itself or reliably
terminate child processes that detach from it.

For deterministic builds:

1. pin the importer or interpreter version in the development environment;
2. include importer scripts, schemas, and configuration files in `inputs`;
3. avoid timestamps and machine-specific absolute paths in generated content;
4. sort source records before writing outputs and diagnostics;
5. bump the pipeline `version` when hidden behavior or protocol assumptions
   change.
