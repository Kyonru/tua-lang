# Game-helper contracts for the adopted Luau analyzer

This is the ordinary contract layer of the migration, not a replacement for
the acceptance gates in [game-domain parity](luau-game-domain-parity.md).
Runtime libraries remain optional Lua modules; analysis-only declarations do
not run their source or become runtime output.

## Trusted contract generation

The shared core generator in `analysis/luau_definitions.rs` consumes the
bundled `builtin_module::MODULES` metadata and the same LuaDoc parser and
source-backed declaration writer used for LuaCATS interfaces. For these
trusted immutable runtime files, authored `@class`, `@field`, `@alias`,
function argument/return/overload and generic declarations are the public
contract. Top-level AST bindings connect exported functions and returned
records to their own declarations. Implementation-private metatable fields
and runtime mutations do not replace those explicit declarations.

This is **not** `builtin_module::module_type`: that legacy implementation
builds a type environment, infers an entire runtime module's exports and
inlines recursive aliases. The adopted generator uses only declarations and
source-backed top-level binding structure, so recursive fluent methods,
typed options, optional values, function overloads and return packs remain
in the native checker. It caches immutable per-runtime definitions in a
process-wide `OnceLock`, not in per-edit analysis. The actual authored
project is checked once by upstream Luau.

For `Rot`, the generic `choice` and `shuffle` declarations come from the
annotated free functions in the same runtime (the fallback field
annotations are dynamic). This preserves element record shape and callback
types after exports and imports. `BoundedQueue` has a native Luau
declaration artifact generated from its immutable trusted Tua declaration
contract. A drift test compares the translation without building a legacy
type environment; production reads the artifact directly. The test-only
old declaration translation can be removed when that source is retired.

## Qualification and runtime identity

`qualified_game_runtime_modules(config)` and
`qualified_game_runtime(config, global)` are the shared source of the
implicit helper name, original canonical runtime key, configuration gate
and (where qualified) a virtual analysis-only explicit require interface.
A virtual interface returns the actual global's `typeof` type in an inert
stub; this retains upstream generics and attached trusted magic functions.
Project-authored runtime replacements remain ordinary module resolution
candidates and must take precedence over generated bundled interfaces.

| Helper | Ordinary migrated contract | Runtime key |
| --- | --- | --- |
| Tween / tween | Typed easing, numeric values, fluent methods, group, both after overloads | `tuatween` |
| Camera | Options, methods, coordinate return packs, callbacks | `tuacamera` |
| Rot | Generics, RNG, map/path, color, noise, dice, FOV, lighting | `tuarot` |
| Log | Scope, literal levels, file/screen options | `tualog` |
| PGM | Decode and raster dimensions/sample access | `tuapgm` |
| AudioDesign | LÖVE-only typed options and Source | `tua.audio.design` |
| Shove | LÖVE-only viewport/layer/effect/profiler contracts | `shove` |
| Scene3D | Ordinary runtime LuaDoc catalog, LÖVE and scene3d.enabled only | `tuascene3d` |
| BoundedQueue | Generic payload, nullable pop, contextual drain callback | `tuaboundedqueue` |
| ObjectPool | Factory-derived item shape, lifecycle callbacks and ordinary methods | `tuaobjectpool` |
| Save | Schema-derived shape/snapshot, typed issues, historical migrations, Store selectors | `tuasave` |
| stateMachine | Source-static state/event unions, event methods, contextual callback inputs/results | `tuastatemachine` |

This table is an ordinary contract qualification, not a claim that the
end-to-end examples, Scene3D assets, runtime inspector, or editor tools
have passed their later milestone gates. Existing ECS, Store, Signal and
Vec2 declarations also use this shared runtime metadata path. ECS and
Store explicit imported module interfaces were checked with their actual
native contextual hooks. The callable `brinevector` and `tuasignal` runtime
tables have additional members beyond the implicit constructor function:
their implicit imports are supported, but a constructor-only interface is
not exposed as a qualified explicit import.

## Narrow checker extensions

The pinned Luau solver accepts a named record with a nonnumeric property
for a structural `{[string]: number}` parameter. That does not prove the
Flux tween values contract. `analyzer/game_magic.hpp` attaches a trusted
marker to the actual Tween/TweenGroup function types and both `after`
overloads. On each freshly checked module, the domain rule visits only
calls carrying those resolved markers and checks their existing upstream
operand TypeIds through normalized scalar facts. Literal field operands
retain exact authored diagnostic positions; nonliteral record values
retain their actual typed property/indexer contract. The rule never
reinfers ordinary expressions or runs a second Frontend. Ordinary overload,
arity and callback type checking remain upstream. Local shadowed modules
do not receive this rule.

ShaderScan's optional preload callbacks use a trusted early contextual
argument hook, supplying the exact resolved job callback type only for
inline lambdas at the actual progress/complete positions. This fixed
all three callback combinations (progress, completion with nil progress,
both). The shader dictionary also reflects the documented nullable lookup
until a successful compile. ShaderScan remains outside the qualified
runtime map until its known on_compiled assignment context and shader
uniform domain precision are qualified; no permissive callback shim is
installed to hide these gaps.

ObjectPool's factory result and annotation-free sibling callback parameters
use the trusted ordered-argument hook with actual upstream inferred return
TypeIds. Save's native extension builds exact schema payloads from resolved
descriptor TypeIds, including imported nested records, arrays, optional fields
and authored singleton enum lists, and specializes ordinary generic snapshot
interfaces. It also contextualizes migrations with historical schema types
and Store bind selectors with state and snapshot types. The additional pinned
required-operands extension preserves nested/independent operand ordering,
without changing the ordinary unmarked solver path. The precise standalone
proofs, negative cases, exact upstream regression suite and remaining runtime
and editor gates are documented in
[ObjectPool](../../scripts/luau-migration/domains/object_pool/README.md) and
[Save](../../scripts/luau-migration/domains/save/README.md).
The [state-machine qualification](../../scripts/luau-migration/domains/state_machine/README.md)
adds source-static event/route facts and exact callback context. The
additional narrow reference-retention pin prevents the actual free callback
parameters from generalizing before the existing upstream expected-argument
gate can supply their types. All upstream tests pass on the exact pin.

## Evidence

The focused source generation test rendered all nine LuaDoc catalogs
deterministically. Direct actual pinned native Frontend controls then
checked the positive and negative fixture for each qualified ordinary
helper. The combined LÖVE/Scene3D catalog with ECS, Store and the ordinary
helpers checked through the same native definition-loader. Rot generic
choice/shuffle, Camera/Scene3D packs, PGM, AudioDesign and Shove retain
typed results; invalid literals and option fields are genuine upstream
errors. Tween additional direct/group/alias/nonliteral/overload controls
verify the numeric values rule. Positive shadowing controls are clean.

BoundedQueue's generic payload and contextual drain callback were
verified directly (number and string fields). The permanent generator and
integration tests are the regression gate. Raw native evidence lives under
the ignored `internal/luau-migration-evidence/m2/game-catalogs/`.

## Remaining specialized gates

BehaviorTree actor context
through combinators, Input control and
pair names, AudioSystem configured names/handles/events, I18n catalog-dependent keys/return values,
Dialogue context/actions/events and shader source/uniform propagation are
domain contracts, not generic dynamic library fallbacks. Keep these gates
explicit until the replacement supplies actual upstream checker types and
authored-span diagnostics. The existing legacy semantic infrastructure
must not be retired before those tests pass.
