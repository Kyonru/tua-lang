---
icon: lucide/folder
---

# Project, build and formatting

Start from the default project configuration and change source paths, emitted code, declaration libraries and formatting.

[← Configuration overview](../configuration.md)

## Root Options {#root-options}

`source`
: Directory containing project source files and assets.

`out`
: Directory where emitted Lua files are written.

`main`
: Source file under `source` that also emits to `<out>/main.lua` for LOVE
entrypoint loading. The source file still keeps its normal mirrored output
path, so `main = "love/boot.tua"` emits both `build/love/boot.lua` and
`build/main.lua`. If another source would also mirror to `<out>/main.lua`,
`tua build` reports an output collision until one of the sources is renamed or
`main` is changed.

`target`
: Runtime target label. The default is `love11-luajit`.

`language`
: Defaults to `"luau"`. Both `.tua` and `.luau` use the same standard
  grammar and upstream type checker. Plain Lua and dialogue keep their own
  grammars.

`extension`
: Additional Luau source suffix. The default is `tua`. Tua discovers
  both `.tua` and `.luau`. The declaration interfaces
  `.d.tua` and `.d.luau` never emit runtime files.

`emit_maps`
: When `true`, `tua build` writes `*.lua.map.json` Tua provenance and standard
`*.lua.map` v3 sidecars next to each generated `.lua` file. They support
generated-Lua navigation, `tua traceback`, and source-mapped Lua debugging;
they are not loaded by the game at runtime.

## Declaration-Only Type Libraries {#declaration-only-type-libraries}

`type_libraries` indexes third-party LuaCATS declarations without treating
them as source files or runtime dependencies. Replace the default
`type_libraries = []` line with one array entry per installed library:

```toml title="tua.toml"
[[type_libraries]]
path = "lib/feel/types"
declaration_prefix = "feel"
runtime_prefix = "lib.feel"
```

Each entry has three required fields:

- `path` is a directory, relative to the project root unless absolute. Tua
  recursively indexes its `.lua` files as declarations.
- `declaration_prefix` is the module namespace used by `---@meta`, such as
  `feel` and `feel.love`.
- `runtime_prefix` is the namespace used by project `require(...)` calls. The
  example maps `---@meta feel` to `require("lib.feel")` and
  `---@meta feel.love` to `require("lib.feel.love")`.

Declaration libraries are analysis-only. Tua never copies, emits, executes, or
packages their files, and the editor performs no network fetching. Luau uses
the declarations to check `require(...)`, and the emitted Lua keeps the
runtime module import.
Changes under configured roots are watched by `tua watch`. The language server
indexes them during workspace reindexing and refreshes changes reported by the
editor.

The installed library owns its declarations. Updating a vendored or
package-managed Feel checkout therefore updates Tua completion without a Tua
release and without bundling Feel itself.

## Emit {#emit}

`annotation_mode`
: Controls annotation-preserving emission for emitted Lua.

- `off` (default) erases Luau types without adding annotation comments.
- `luacats` emits LuaCATS-compatible comments derived from available type
  information.

LuaCATS output includes:

- resolved structural contracts for imported aliases, so downstream Lua tools
  can read the generated type comments.
- `---@alias` for exported type aliases.
- `---@type` for annotated locals.
- `---@param` and `---@return` for function signatures.
- `---@field` for stable table/object fields.

## Format {#format}

The built-in formatter is Rust-native and is used by `tua fmt` plus LSP
`textDocument/formatting`, `textDocument/rangeFormatting`, and
`textDocument/onTypeFormatting`. It removes leading and trailing empty lines
and collapses consecutive empty lines between code sections to one. Empty
lines inside multiline strings and block comments are preserved.

```toml
[format]
indent_style = "spaces"
indent_width = 2
line_width = 100
quote_style = "auto-double"
line_ending = "lf"
final_newline = true
```

`indent_style`
: `spaces` (default) uses `indent_width` spaces per nesting level. `tabs` uses
  one tab per nesting level.

`indent_width`
: Spaces per indentation level when `indent_style = "spaces"`.

`line_width`
: Preferred maximum line width for line-aware groups.

`quote_style`
: `auto-double` (default) prefers double quotes, choosing single quotes when that
  avoids escapes. `preserve` keeps each short string's source delimiter. `double` or `single`
  consistently rewrites complete short strings while preserving their values.
  Long-bracket strings are never rewritten.

`line_ending`
: `lf` or `crlf` writes that line-ending convention. `preserve` follows the
  source document's convention.

`final_newline`
: Writes a final newline using the selected line-ending convention.

## Default Config {#default-config}

Fresh projects created by `tua init` record the Luau default explicitly.

```toml
language = "luau"
source = "src"
out = "build"
main = "main.tua"
target = "love11-luajit"
extension = "tua"
emit_maps = true
type_libraries = []
asset_pipelines = []
package_pipelines = []

[emit]
annotation_mode = "off"

[format]
indent_width = 2
line_width = 100
quote_style = "auto-double"
final_newline = true

[jit]
enabled = false
variable_type_drift = true
table_shape_drift = true
hot_loop_hints = true

[ecs]
enabled = true
backend = "tua"

[i18n]
enabled = false
default_locale = "en"
fallback_locale = "en"
catalogs = []

[diagnostics]
rules = true
duplicate_keys = false
missing_requires = true
self_assignments = false
doc_annotations = false
undefined_variables = false
unused_locals = false
unused_parameters = false
use_before_definition = false
duplicate_parameters = false
bad_requires = false
impossible_boolean_expressions = false
duplicate_if_conditions = false
duplicate_binary_operands = false
float_equality = false
const_assignments = false
assignment_arity = false
local_declaration_arity = false
unused_assignments = false
binary_operator_type_mismatches = false
uncalled_local_functions = false
inline_ignores = true
inline_ignore_scopes = ["tua-ignore-line", "tua-ignore-next-line", "tua-ignore-file"]
inline_ignore_max_per_file = 0
globals = []
severity = {}
```
