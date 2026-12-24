---
icon: lucide/code-2
---

# Editing and navigation

Use the compiler-backed editor for everyday writing, diagnostics, navigating to definitions, formatting and safe renames.

[← Language Server overview](index.md)

## Everyday Editing {#everyday-editing}

Opening a standalone `.tua` or `.luau` file enables checked hover, completion,
diagnostics, and formatting. New untitled Tua buffers also use single-file
Luau analysis. Use `tua.toml` to configure shared module resolution and
runtime settings across a project.

### Diagnostics And Incomplete Code {#diagnostics-and-incomplete-code}

The server publishes parser, type, project, lint, asset, LOVE, and domain
diagnostics with stable `TLxxxx` codes. The editor and `tua check` use the
same diagnostic rules for syntactically complete project snapshots. See
[Diagnostic Codes](../luahelper-code-matrix.md) for code definitions and
[Configuration](../../getting-started/configuration/diagnostics.md#diagnostics) for project settings.

Upstream type errors use `TL1100` and retain the upstream explanation and
authored source range.

Standard lint rules are published by default. Set `diagnostics.rules = false`
(or use the `tua.diagnostics.rules` override) to disable them.
Undefined-variable `TL4004` diagnostics are errors in Tua sources, so editors
show misspelled or undeclared names as red file problems. They remain warnings
in plain Lua sources, where runtime-provided globals are common; projects can
declare accepted globals through `diagnostics.globals`.
Formatting differences are not diagnostics; editor formatting and
`tua fmt --check` use the separate formatter.

While typing, Tua publishes current-file diagnostics first, then project-aware
results after a short debounce. It defers import-dependent type mismatches to
the project pass to avoid showing stale errors. Saving requests a project
refresh immediately.

Analysis runs in background workers where needed. Results from older document
versions are cancelled or discarded; inlay hints have a separate worker lane.

Qualified Tua domain diagnostics retain actual authored component, schema,
asset and configuration locations.

Open documents retain their last valid semantic facts while syntax is
temporarily incomplete. Completion uses the current cursor context with those
facts on both manually invoked and trigger-character requests, while hover and
inlay hints remain useful until valid project analysis is available again.
A callback whose only statement is an unfinished member access retains its
parameter scope. Known event record fields and inferred loop variables use
their semantic types in hover as well as completion.

An incomplete provider still shows current parser diagnostics. Consumers
see changes to its public types that Luau can recover. If the edit breaks
the public interface, consumers keep its last checked types until Luau can
check the interface again. Definition targets use verified current source
ranges.

Parse-independent Lua, LOVE, keyword, snippet, and module-path candidates stay
available even when no valid semantic snapshot exists yet. Ordinary type
errors do not reduce completion availability.

Member completion follows typed indexed receivers such as `items[index].` and
`State.allBullets[b].`, including incomplete edits and unsaved imported types.
Nested indexes retain their element types; dynamic `any` receivers do not
invent members.

Member completion, hover, and signature help follow typed call results such as
`makeLabel():draw(...)` and LOVE constructor chains, including incomplete calls.
A no-result method such as `Text:set(...)` ends the chain: it does not
return a Text receiver. Standard Luau inferred method and generic result
types carry through actual module imports. The core maps native editor
locations to current authored source spans; generated library definitions
retain their actual declaration identity where available.

Exact-code inline suppressions use the same syntax as `tua check` and are
enabled by default:

```tua
-- tua-ignore-file TL4048

-- tua-ignore-next-line TL4018
player.setFilter("nearest")

local legacy: number = "soon" -- tua-ignore-line TL1100
```

The file form must be the first nonblank line. Empty directives and broad
category suppressions are invalid. Projects can disable source suppressions
with `[diagnostics].inline_ignores = false` in `tua.toml` or
`tua.diagnostics.inlineIgnores` in VS Code. Invalid codes and suppressions that
match no diagnostic still produce warnings. A suppression hides a diagnostic;
it does not change inference or generated Lua.

For diagnostics with a suppressible exact code, the editor offers
`Suppress TLxxxx for this line` and `Suppress TLxxxx for this file` quick
fixes. The line action uses a same-line comment when possible and preserves an
existing trailing comment by inserting a next-line directive instead. The file
action extends an existing header directive when present. These actions follow
the project's enabled scopes and are absent when inline ignores are disabled.

The LSP boundary uses UTF-16 positions, including edits and navigation after
non-BMP characters such as emoji. Tua's graph and inspector navigation use the
same encoding; core compiler source columns are converted at the server boundary.

### Navigation And Symbols {#navigation-and-symbols}

Tua supports definition, type definition, implementation, references, prepare
rename, rename, document highlights, document symbols, workspace symbols,
document links, call hierarchy, and reference code lenses.

In standard Luau, generic types and type packs navigate to their own
declarations. References and rename keep nested declarations with the same
name independent.

Definition and references follow global functions introduced by a static
runtime `require`, including transitive imports. A use must resolve to a
unique reachable declaration through unconditional loaders. Local
shadows retain their own references.

Cross-file navigation uses the project module graph for `.tua`, `.luau` and
indexed `.lua` modules. Known aliases, exported types, members, LuaDoc symbols,
LOVE builtins, and static asset strings navigate to their source or generated
stub. Dynamic dispatch through `any`, runtime-built tables, or unresolved
modules returns no speculative location.

Go to Definition on a type annotation follows its alias to the authored
declaration, including namespaced types reached through re-exports. Go to
Type Definition follows an annotated local to that type. On a primitive
member such as `player.hp`, it can open the field that declares the type.

In standard Luau projects, Go to Implementation follows a checked function
value to its authored body, including local aliases, methods, and module
re-exports. Calls through a function parameter or a reassigned value can have
several runtime targets and return no speculative locations.

Built-in helper configuration fields navigate to generated virtual schema
documents. Names derived from static source retain their source identity:
`store` watcher keys navigate to the initial state field, sprite animation
members navigate to the named animation entry, and state-machine event methods
and callback keys navigate to the event or state string that created them.
Fields read from a local `store:get()` result navigate to that store's initial
state key when the store is constructed in the same file.

Standard Luau structural types, prototype methods, ordinary functions, loop
bindings and imported exports use upstream declaration
identities for navigation, references, and rename. Resolved named table-shape
fields are renameable when the underlying declaration identity is known.
Find All References includes the authored table keys that expose a checked
function value. Renaming an imported member updates its export key and callers.
Renaming the local function updates its declaration and lexical uses.
Diagnostics and generated-Lua source maps refer to original typed source.

Renaming a source or asset file can update unambiguous static `require(...)`
and LÖVE asset paths through LSP file-operation edits.

Completion also follows unsaved incomplete member accesses. Types and edits
come from the same retained upstream analysis as ordinary diagnostics; Tua's
domain rules add source-derived members, not a separate editor type system.

### Formatting {#formatting}

For **Format Document**, format-on-save setup, and layout options, see
[Formatter](../formatter.md).

The server provides full-document, range, and on-type formatting. Invalid
documents are not reformatted. Range formatting keeps edits inside the selected
range, while on-type formatting limits edits to stable local changes after
newlines and common closing syntax.

Project defaults come from `tua.toml`:

```toml
[format]
indent_width = 2
line_width = 100
quote_style = "auto-double"
final_newline = true
```

VS Code can override them with `tua.format.indentWidth`,
`tua.format.lineWidth`, `tua.format.quoteStyle`, and
`tua.format.finalNewline`. A `null` editor value inherits the project setting.

### Refactors And Code Actions {#refactors-and-code-actions}

Value and type alias rename conservatively refuse replacement names found in
affected files, including free names that a new local could capture. Generic
type and type-pack rename checks the owning function, function type or type
alias. LuaCATS generic rename checks the authored function contract.

Quick fixes and source actions include:

- fixing safe diagnostics in the current file, including isolated
  self-assignments to local variables;
- suppressing one exact diagnostic code for its line or for the file; these
  explicit actions are excluded from safe fix-all;
- manually renaming a duplicate table key when the intended replacement is
  known; this intent-dependent edit is excluded from safe fix-all;
- removing unused local values and function declarations when their complete
  source range is compiler-proven;
- sorting adjacent, compiler-resolved static imports and removing unused
  import bindings;
- changing known LOVE object calls from `.` to `:`;
- rewriting checked LOVE image, static audio, and streaming audio calls to
  the `image`, `sound`, and `music` helpers in typed source;
- generating missing core LOVE callbacks in their runtime order;
- generating missing record methods when a checked structural contract
  identifies their signatures and the target table. Each generated method
  throws a placeholder error until you implement it;
- adding inferred local annotations;
- extracting expressions to locals or parameterized local functions;
- inlining stable local bindings;
- generating named table types from stable local tables;
- wrapping repeated zero-argument constructors in an `objectPool` helper.

Tua only offers a transformation when the compiler can establish a safe source
range and identity. Dynamic cases remain unchanged.

Import source actions are explicit edits. Removing an unused binding leaves
its `require` at the same location so the module still initializes. Organize
Imports sorts eligible groups around those calls. Sorting can change the
initialization order within a group. Dynamic and shadowed calls separate groups.

On stock Lua targets, an unconditional literal `require` can supply a global
function to the calling module. When the checker can establish one provider and
an initialization order, hover shows the checked signature and documentation
and go to definition opens the provider's source.

### Editing `tua.toml` {#editing-tuatoml}

The VS Code client sends `tua.toml` documents to the same server. Configuration
files receive section and key completion, enum and default-value completion,
hover documentation, diagnostics, and unknown-key quick fixes. They are handled
as project configuration rather than parsed as Tua source.

See [Configuration](../../getting-started/configuration/index.md) for every option and its default.
