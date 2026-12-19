---
icon: lucide/repeat-2
---

# Lua Interop

Keep ordinary `.lua` modules and Luau sources in the same Tua project.
Both `.tua` and `.luau` compile to Lua, and authored `.lua` files are copied
into an out-of-tree build.

!!! info "One project, one Lua module system"
    Both Lua and Luau use `require("module")`. Tua uses literal require
    paths for project resolution and editor navigation, and emits a normal
    Lua require with the resolved module key.

For a first two-file project, start with [Modules And Imports](modules.md).
This guide covers mixed Lua and Luau projects, migration, and LuaCATS contracts.

## Choose a guide

| Task | Read next |
| --- | --- |
| Use Lua and Luau modules together | [Share modules between Lua and Luau](lua-interop/modules.md) |
| Adopt Luau around existing game services | [Migrate existing Lua code](lua-interop/migration.md) |
| Describe a Lua library or a dynamic module | [LuaCATS and library contracts](lua-interop/contracts.md) |

## Choose A Module Form

| Form | Use it for | Runtime output |
| --- | --- | --- |
| `require("module")` | A module by its package or project name | Preserves the module key or uses the resolved canonical key. |
| `require("./player")` | A module relative to the current source file | Emits the resolved project module key. |
| `require(moduleName)` | A name computed at runtime | Passes the name to the Lua loader. |

Static imports reject parent traversal such as `require("../shared")`. Use a
project module name such as `require("shared")` or `require("engine.shared")`.

A typical mixed project needs no special directory:

```text
src/
|-- main.tua
|-- player.luau
`-- legacy.lua
```

During `tua build`, Luau sources emit as Lua and plain Lua sources are copied
unchanged when the source and output roots differ. Both load through the same
runtime module paths under `build/`.

Both typed suffixes use standard Luau syntax and checking by default.
Generated files pass a final Lua 5.1 syntax check
before Tua returns an emission artifact. Plain `.lua` modules can use
LuaJIT syntax such as `goto`, labels and number suffixes. When Luau
cannot parse that syntax, a statically known export or a LuaCATS
contract supplies the module's types. With a LuaJIT target, a statically
known long-long or imaginary literal keeps its cdata type in the checked
module interface. In LuaJIT source using this syntax, hover and inlay hints
can show the type of a scalar literal assigned to a local with no later assignment.

In ordinary Lua, arithmetic on decimal string literals and numeric literals
keeps its stock Lua meaning. For example, `"2.5" + 3` has a checked numeric
result in a Lua module. In a typed Luau file, use a numeric expression or
convert a string explicitly with `tonumber`.

Lua files that use `---@param` and `---@return` to fully describe top-level
local functions can retain their authored bodies for upstream checking when
Luau accepts the source syntax. This includes top-level `---@alias`
declarations, unbounded `---@generic` parameters, and scripts that do not
return a module value. Hover and diagnostics use the original Lua locations.
Importers see checked contracts for exported functions. The build copies
the original Lua file unchanged.

When a Lua module has a paired declaration, importers use the declaration's
types. Opening the Lua runtime in the editor gives you inlay hints from its
current code when Luau accepts its syntax, including unsaved edits.

A LuaCATS contract can also use a type exported by a project module. For
example, with `local Types = require("types")`, a parameter can use
`---@param input Types.Payload`. A generated interface for LuaJIT-only
source keeps that checked type dependency and its original source location.

Lua-only projects also validate authored Lua syntax in `tua check` and
`tua build`. A LuaJIT script with no static export can receive syntax
diagnostics in the editor. Importing it from checked Luau still requires a
qualified module interface. An incomplete member expression such as `State.` can still use an intact `require` to complete
checked fields. The syntax diagnostic stays visible while editing.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| A required Lua module is `any` | Return a statically visible table and annotate its public functions or values. |
| `TL1013` reports that an imported Lua module cannot be checked | Fix the reported syntax or interface problem. For LuaJIT-specific source, expose a qualified LuaCATS or paired Luau declaration interface. |
| A module field does not complete | Confirm the field is present in the returned export table rather than added dynamically later. |
| A module path is unresolved | Check `source`, file location, spelling, and the configured require-path separator. Use `require` for external packages. |
| A parent relative import is rejected | Replace `require("../shared")` with a project module name such as `require("shared")`. |
| Lua cannot load a Luau module | Run `tua build` and execute from the output directory so Lua sees the emitted `.lua` file. |
| Generated Lua has no type comments | Set `[emit].annotation_mode = "luacats"`; the default is `"off"`. |
| A malformed annotation stays quiet | Enable `[diagnostics].doc_annotations`. |

!!! warning "Static analysis never executes project Lua"
    Tua does not run `require(...)`, callbacks, metatable setup, or library code
    to discover types. Computed exports and runtime-only identities remain
    `any` unless a stable annotation or statically visible shape describes
    them.

## Practical Guidance

- Keep module return tables explicit.
- Annotate public parameters, returns, callbacks, and exported shapes rather
  than every internal local.
- Prefer literal `require(...)` for known Tua project modules and `require(...)`
  for Lua or dynamic package boundaries.
- Enable LuaCATS emission when generated Lua is a public or editor-consumed
  artifact.
- Use `any` deliberately when a value is genuinely dynamic.

## Section links

Find a specific section or follow an older bookmark.

??? info "Share modules between Lua and Luau"

    - <span id="use-tua-runtimes-from-lua"></span>[Use Tua Runtimes From Lua](lua-interop/modules.md#use-tua-runtimes-from-lua)
    - <span id="use-a-lua-module-from-tua"></span>[Use A Lua Module From Tua](lua-interop/modules.md#use-a-lua-module-from-tua)
    - <span id="large-generated-modules"></span>[Large Generated Modules](lua-interop/modules.md#large-generated-modules)
    - <span id="import-tua-modules-statically"></span>[Import Tua Modules Statically](lua-interop/modules.md#import-tua-modules-statically)
    - <span id="share-types-without-runtime-imports"></span>[Share Types Without Runtime Imports](lua-interop/modules.md#share-types-without-runtime-imports)
    - <span id="use-a-tua-module-from-lua"></span>[Use a compiled Luau module from Lua](lua-interop/modules.md#use-a-tua-module-from-lua)
    - <span id="preserve-types-for-lua-tools"></span>[Preserve Types For Lua Tools](lua-interop/modules.md#preserve-types-for-lua-tools)

??? info "Migrate existing Lua code"

    - <span id="migrate-singleton-tables-and-mixins"></span>[Migrate Singleton Tables And Mixins](lua-interop/migration.md#migrate-singleton-tables-and-mixins)
    - <span id="keep-existing-timers-and-engine-services"></span>[Keep Existing Timers And Engine Services](lua-interop/migration.md#keep-existing-timers-and-engine-services)

??? info "LuaCATS and library contracts"

    - <span id="use-typed-lua-standard-libraries"></span>[Use Typed Lua Standard Libraries](lua-interop/contracts.md#use-typed-lua-standard-libraries)
    - <span id="luadoc-support"></span>[LuaDoc Support](lua-interop/contracts.md#luadoc-support)
    - <span id="type-bearing-tags"></span>[Type-Bearing Tags](lua-interop/contracts.md#type-bearing-tags)
    - <span id="typing-legacy-class-builders"></span>[Typing Legacy Class Builders](lua-interop/contracts.md#typing-legacy-class-builders)
    - <span id="external-declaration-libraries"></span>[External Declaration Libraries](lua-interop/contracts.md#external-declaration-libraries)
    - <span id="supported-type-forms"></span>[Supported Type Forms](lua-interop/contracts.md#supported-type-forms)
    - <span id="overloads-and-typed-varargs"></span>[Overloads And Typed Varargs](lua-interop/contracts.md#overloads-and-typed-varargs)
    - <span id="parsed-metadata"></span>[Parsed Metadata](lua-interop/contracts.md#parsed-metadata)
    - <span id="builtins-love-and-external-apis"></span>[Builtins, LOVE, And External APIs](lua-interop/contracts.md#builtins-love-and-external-apis)
