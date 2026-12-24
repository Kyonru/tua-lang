---
icon: lucide/list-checks
---

# Diagnostics and severity

Choose diagnostic rules, accepted globals, severity overrides and source suppressions for the whole project.

[← Configuration overview](index.md)

## Diagnostics {#diagnostics}

In generated `tua.toml` files, `diagnostics.rules = true` enables the standard
diagnostic set. The dedicated diagnostic switches that follow are additional
opt-in policies: their generated `false` values do not turn off a standard
rule.

Formatting and linting are independent: `[format]` controls `tua fmt`, while
`[diagnostics]` controls code-quality guidance. `tua lint` always enables the
standard rules for that command. Those rules are enabled by default for
`tua check` and editor diagnostics; set `rules = false` to opt out there.
`tua lint --strict` adds the broadly applicable Tua-specific optional lints;
the direct-call-only and project-policy heuristics remain opt-in. See
[Formatter](../../tooling/formatter.md), [Linter](../../tooling/linter/index.md), and
[Diagnostic Codes](../../tooling/luahelper-code-matrix.md).

```toml
[diagnostics]
rules = true
duplicate_keys = true
missing_requires = true
self_assignments = true
doc_annotations = true
undefined_variables = true
unused_locals = true
unused_parameters = true
use_before_definition = true
duplicate_parameters = true
bad_requires = true
impossible_boolean_expressions = true
duplicate_if_conditions = true
duplicate_binary_operands = true
float_equality = true
const_assignments = true
assignment_arity = true
local_declaration_arity = true
unused_assignments = true
uncalled_local_functions = false
max_cyclomatic_complexity = 0
divide_by_zero = false
almost_swapped = false
mixed_tables = false
inline_ignores = true
inline_ignore_scopes = ["tua-ignore-line", "tua-ignore-next-line", "tua-ignore-file"]
inline_ignore_max_per_file = 0
globals = ["love", "_G"]

[diagnostics.severity]
TL4035 = "allow"
TL4045 = "error"

[emit]
annotation_mode = "luacats"
```

`duplicate_keys`
: Reports runtime-equivalent literal keys in table constructors, explicit
  indices that collide with list entries, and repeated named fields in table
  type shapes.

`rules`
: Controls the standard lint rules for `tua check` and language server
diagnostics. They are enabled by default. Individual options can enable
their rules when the standard group is disabled. `tua lint` always enables
the standard rules for its run. See [Linter](../../tooling/linter/index.md) for the rule map and
target-specific exclusions.

`missing_requires`
: Reports literal `require("module")` calls that Tua
  cannot resolve from the current project layout. This high-confidence runtime
  failure is enabled by default. Set this to `false`
  for unresolved named modules supplied by the stock Lua runtime. The checker
  treats their values as `unknown`. Relative and aliased paths, type-only
  imports, and invalid or conflicting paths still receive diagnostics.

`self_assignments`
: Reports assignments such as `player.hp = player.hp`.

`doc_annotations`
: Reports malformed supported LuaHelper/LuaLS-style doc annotations such as
`---@param` without a parameter type.

`undefined_variables`
: Reports variable reads that are not known locals, parameters, configured
globals, Lua builtins, LOVE globals, or known module exports.

`unused_locals`
: Reports local bindings and direct user-global function declarations that are
never read.

`unused_parameters`
: Reports function parameters that are never read.

`use_before_definition`
: Reports local reads before the local declaration when Tua can prove the
ordering.

`duplicate_parameters`
: Reports repeated parameter names as `TL4043` without enabling every standard
rule.

`bad_requires`
: Enables broader module-graph guidance such as ambiguous candidates and
  require cycles. Invalid or escaping static paths receive correctness
  diagnostics regardless of this setting.

`impossible_boolean_expressions`
: Reports boolean/equality expressions that Tua can prove are impossible.

`duplicate_if_conditions`
: Reports structurally repeated conditions in one `if`/`elseif` chain.

`duplicate_binary_operands`
: Reports structurally repeated operands in boolean chains and suspicious
  expressions such as `value == value`.

`float_equality`
: Reports direct equality checks where either operand is a floating-point
  literal. It does not currently propagate non-integral facts through names or
  arithmetic expressions.

`const_assignments`
: Reports assignments to values Tua treats as constant.

`assignment_arity`
: Reports assignments whose explicit value count does not match the target
count. A shortage ending in a direct call or varargs remains permissive because
the final expression may produce multiple values. Ending a shortage with
explicit `nil` also silences the warning and records that the missing values are
intentional.

`local_declaration_arity`
: Applies the same explicit-value-count check to local declarations.

`unused_assignments`
: Reports initial values, parameter values, and reassignments that are
  overwritten before being read, plus final local assignments whose value is
  never read. This complements `unused_locals`, which reports the declaration
  itself. The check uses straight-line writes and is conservative around
  branches, loop exits, and captured locals.

`binary_operator_type_mismatches`
: Accepted for compatibility with older configuration files. Luau checks
  incompatible operands such as `1 + "hp"` under the active type-checking mode.

`uncalled_local_functions`
: Reports local functions that are referenced as values but never directly
called or exported by the module. Passing a function to a signal, ECS system,
or event API can still trigger the warning because the check recognizes
direct calls. It remains opt-in even under `tua lint --strict`.

`max_cyclomatic_complexity`
: Reports `TL4070` when one function exceeds the configured cyclomatic
complexity. `if`/`elseif`, loops, `and`/`or`, and conditional expressions add
decision points; nested functions are measured separately. Zero disables the
rule. It remains opt-in under `tua lint --strict`.

`divide_by_zero`
: Reports `TL4071` for division by a literal zero unless both operands are
literal zero. This is style guidance because supported Lua runtimes can produce
infinities instead of throwing. It remains opt-in under `tua lint --strict`.

`almost_swapped`
: Reports `TL4072` for adjacent simple-name assignments such as `a = b`
followed by `b = a`. Field, index, call, and multi-target assignments remain
permissive. It remains opt-in under `tua lint --strict`.

`mixed_tables`
: Reports `TL4073` when one table literal contains both sequential entries and
keyed fields. Mixed tables are valid Lua, so this project-policy rule remains
opt-in under `tua lint --strict`.

`love_callback_order`
: Reports `TL4076` when a top-level `love.load`, `love.update`, or `love.draw`
is defined after a callback that LÖVE runs later. The expected order is
`love.load`, `love.update`, `love.draw`. Enabled by default; set it to `false`
to turn the warning off.

`severity`
: Overrides individual diagnostic codes with `allow`, `hint`, `info`,
  `warning`, or `error`. `allow` suppresses the diagnostic. Keys must be exact,
  known codes such as `TL1100`. Configuration loading rejects unknown codes
  and levels. Upstream Luau reports argument-count, argument-type, and
  return-type errors under `TL1100`.

`inline_ignores`
: Enables exact-code diagnostic suppression comments. This is enabled by
default; set it to `false` when a project wants to forbid source suppressions.

Supported comments are:

```lua
-- tua-ignore-file TL4048

-- tua-ignore-next-line TL4018
player.setFilter("nearest")

local count: number = "soon" -- tua-ignore-line TL1100
```

`tua-ignore-next-line` applies to the immediately following line.
`tua-ignore-line` applies to diagnostics on the same line. `tua-ignore-file`
applies throughout the file and must be its first nonblank line.

Every directive requires at least one exact code such as `TL1100` or `TL4048`.
Multiple exact codes may be listed. Empty directives, category names, and broad
groups such as `TL4000` report `TL4025` instead of hiding unrelated diagnostics.

!!! warning "Suppressions do not change program behavior"
    Invalid codes and unused suppressions produce warnings. A suppression only
    hides matching diagnostics; it never changes type inference or emitted Lua.

`inline_ignore_scopes`
: Lists the suppression directives accepted by this project. The default allows
same-line, next-line, and header-only file suppressions.

`inline_ignore_max_per_file`
: Limits the number of accepted suppression comments per file. `0` means
unlimited.

`globals`
: Adds project-specific global names that should be accepted by diagnostics and
linting.
