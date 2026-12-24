---
icon: lucide/lightbulb
---

# Completion and type information

Find out how completion, hover, signature help, inlay hints and highlighting use checked types as you write.

[← Language Server overview](index.md)

## Completion, Hover, And Signature Help {#completion-hover-and-signature-help}

Completion combines syntax context with local and project semantics. It covers:

- locals, parameters, functions, fields, aliases, arrays, and module
  exports;
- exported project types, with qualified erased type-only import edits and
  unknown-type import quick fixes;
- Lua builtins and supported LuaDoc tags, types, and generated annotations;
- literal `require(...)` paths, module members, and auto-import candidates;
- LOVE globals, object methods, enums, callbacks, and asset paths;
- expected-type table constructors, including union discriminators, recursive
  array/table members, and contextually typed callbacks from configured
  declaration libraries;
- table configuration for sprites, state machines, stores, ECS, object pools,
  Signals, and other Tua helpers;
- statement snippets for `if`/`then`/`end`, loops, `repeat`/`until`, `do`/`end`,
  functions and common game-helper workflows.

In an adopted `.tua` or `.luau` file, completion and quick fixes can qualify
an exported type with an in-scope namespace such as `Types.Player`. They
reuse the existing `require`. For a separate declaration module, selecting an
exported project type in a type annotation can insert an erased alias such as
`type Player = index<typeof(require("./types")), "Player">`. The checked
module must export the type and the corresponding contract field. The alias
and its `require` are erased when Tua emits Lua.

Value completion can also qualify an exported function or field as
`Factory.makePlayer` when that module is already required. The edit uses
the current source binding and its checked type. For a project module
that the file has yet to require, completion can insert a standard
`local Factory = require("./factory")` and qualify the value. New imports
use the project's require paths and follow the existing top-level require
declarations.

For comment placement, supported annotation effects, and the **document function**
completion, see [Comments And Documentation](../../luau-and-lua/comments.md).

Normal `require(...)` and non-relative static-import path completion use the
same ordered workspace require roots as module resolution. Child-relative
imports continue to complete from the current file's directory. In a multi-root
workspace, module resolution uses the importing file's project roots rather
than another project's same-name module. Explicitly invoked identifier
completion includes the same project auto-import candidates as other triggers.

Function and method items can insert argument placeholders when the client
advertises snippet support. Clients without that capability receive plain
callable names and no template-only snippets. Known literal choices become
snippet choices, and LOVE object methods prefer colon-call syntax. Completion resolve adds documentation, signatures, source context, and
LOVE wiki links when available.

Optional and defaulted parameters are marked with `?` in native hover/signature
labels; a required parameter accepting `nil` remains required. Member candidates
that require quoted bracket access are omitted after a dot or colon.
After a colon, completion lists callable members; use a dot to access data
fields.

Type auto-imports are offered only in type positions. They reuse existing
named imports and namespaces, recognize equivalent specifiers for the same
module, and include aliases exposed through type re-exports.

Configured declaration-only libraries are indexed during workspace reindexing
and refreshed for file changes reported by the editor.
Their `---@meta` modules can describe the runtime module returned by a different
`require(...)` prefix, without copying the declarations into a build or
fetching packages from the editor. See
[Declaration-Only Type Libraries](../../getting-started/configuration/project.md#declaration-only-type-libraries).

Hover reports inferred or declared types, documentation, module context, asset
metadata, and LOVE documentation. Short types stay inline, while complex tables,
unions, callbacks, tuples, and dictionaries use width-aware multiline formatting.
For an indexed assignment, hover reports the collection, index, and assigned
value independently; the assignment operator itself is not presented as a
comparison expression.

Hover on an imported member can show the declaration's module and authored
documentation. For LuaCATS exports, hover includes the function's prose and
inline parameter and return descriptions. The same query sees unsaved changes
to the Lua module that supplies the interface.

Nested fields and callback parameters inside built-in helper configurations such
as `spriteSheet({...})`, `stateMachine({...})`, and `objectPool({...})` use their
expected schema instead of collapsing to the enclosing call's result type.

Signature help appears after `(` and `,`, re-evaluates at `)`, and supports
overloads, optional parameters, typed varargs, multiple returns, callback aliases,
and parameter documentation. Empty call slots select a zero-argument overload
when available; typing an argument selects an overload with room for that
argument without removing the other alternatives.

Signature help shows the checked argument and return types for a resolved
generic call once the supplied arguments are complete. The declaration supplies
parameter names and optional slots. This also works for Lua modules with
LuaCATS generic annotations. Calls that exceed the editor's type graph limit
keep the generic declaration visible.

Static `stateMachine({...})` calls share one derived model across completion,
hover, signature help, checking, inlay hints, inspection, and the experimental
source-linked graph preview. See
[State Machines](../../features/state-machines.md) for the generated event and callback
surface.

Static `store({...})` calls likewise share one inferred state model across
completion, hover, signature help, checking, and module exports. Keyed `watch`
signatures are derived from that model. See [State Stores](../../features/stores.md).

Literal `Save.contract` schemas infer the snapshot shape for completion,
hover, signature help, and checking, including imported contracts. `select`
callbacks in a store binding complete the store's state fields. Invalid
literal slots, versions, root schemas, duplicate record fields, and missing
defaults receive static diagnostics; disk failures remain runtime issues. See
[Typed Save Contracts](../../features/save-contracts.md).

Static `input({...})` calls derive Baton control and pair names once for
completion, hover, signature help, checking, inlay hints, and module exports.
Source strings complete LOVE keys, scancodes, gamepad axes, buttons, and hat
directions. See [Input](../../features/input.md).

!!! info "Experimental completion stays local"
    **Tua: Toggle Experimental Completions** controls contextual sequence
    ranking and compiler-generated multi-token suggestions for the workspace.
    Both are off by default.

    **Tua: Toggle Deterministic Inline Completions** controls source-only ghost
    text for the workspace. It is also off by default and does not enable
    Ollama.

    **Tua: Toggle Local Ollama Completions** separately opts into model-backed
    inline ghost text. The extension sends a bounded prefix, suffix, language
    contract, and visible type facts directly to a configured loopback Ollama
    server, then asks Tua to validate the candidate in a cloned analysis host.
    Normal completion-menu results never go through Ollama.

## Inlay Hints And Highlighting {#inlay-hints-and-highlighting}

The server supplies inferred type hints and parameter-name hints. Use
**Tua: Select Inlay Hint Mode** to choose:

- **Full** for all server hints;
- **Compact** for VS Code-truncated hints;
- **Types Only** or **Parameters Only**;
- **Off** for Tua files.

The extension combines immediate TextMate highlighting with compiler semantic
tokens. Semantic tokens distinguish types, classes, enums, functions, methods,
parameters, variables, properties, namespaces, events, labels, and annotations,
including declaration, readonly, deprecated, modification, and default-library
modifiers. Standard Luau structural aliases receive type highlighting,
checked colon calls receive method highlighting, and direct `require` paths
receive namespace highlighting. When a stock Lua module has a LuaCATS
interface or a separate declaration file, its editor highlighting uses the
authored Lua comments and lexical bindings.

Resolved `---@deprecated` declarations and uses receive the deprecated modifier.
Required-module completion items use the standard LSP deprecated tag, and hover
shows any replacement guidance carried by the annotation.

Full-document, range, and delta token requests use the same classification.
Lossy semantic highlighting keeps useful categories during temporary syntax
errors. The active theme controls colors; use **Developer: Inspect Editor Tokens
and Scopes** to inspect the token at the cursor.

Themes that render variables and properties identically can override only Tua
properties:

```json
"editor.semanticTokenColorCustomizations": {
  "rules": {
    "property:tua": "#4EC9B0"
  }
}
```
