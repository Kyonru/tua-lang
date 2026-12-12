# Dialogue contracts on the retained upstream checker

The trusted declaration artifact is generated from
`vendor/runtime/tuadialogue/contract.tua` using the separately pinned offline
migration planner. Its SHA-256 identifies the source declaration. A small
explicit transform prefixes public aliases, gives actual receiver types,
retains optional arguments and return packs, and declares the relational
factory slots. The production checker does not parse the old declaration or
execute the runtime.

`dialogue_magic.hpp` projects actual native Save.shape payload TypeIds:
context facts and locals, typed replacements, recursively read-only views,
checkpoint locals, event readers and discriminated notification unions,
and action handlers whose payload and request context reaches the callback
body before ordinary checking. Actual registry definition origins survive
module re-exports. Plain players cannot consume a known registry-bound
document, and known mismatched registry origins are rejected. Unknown
handler names and closed Save record extras remain errors. The pinned
upstream record read-only property is used directly; a narrow checked
receiver mutation guard also preserves array index and stock table mutator
read-only behavior (including aliases of the actual mutators).

The independent .tdialogue parser and unchanged stock Lua data emitter
produce the analysis-only document initializer. Core attaches a typed
document record with the actual imported registry fields. The native
`dialogue_document.hpp` postcheck reads the real checked TypeIds of that
initializer, validates required/unknown JSON fields and leaf values against
the actual Save schemas, resolves optional context and local paths, checks
the independent condition instruction DSL and typed action/event names,
and reports at the projected authored span. It does not infer ordinary
expressions. Source and runtime identities are preserved by the shared
projection and resolver. An explicit programmatic literal document gets
the same relationship validation; a genuinely dynamic document stays at
the runtime validation boundary.

Reproduce the isolated native controls:

    E=internal/luau-migration-evidence
    python3 scripts/luau-migration/domains/dialogue/verify.py \
      --deps "$E/m1/deps" --native-libs "$E/m2/native-libs/static" \
      --context "$E/m2/game-catalogs/audio/repro/context" \
      --converter "$E/m6/standalone-converter/legacy_convert" \
      --evidence "$E/m5/dialogue-repro"

The positive test needs no handler annotations and uses real upstream
discriminated union narrowing. The negatives qualify incorrect context and
local values, nested record writes, index assignments, aliased table
mutators, closed record extras, wrong effects and mismatched constructor
identity. Projected document controls cover imported registry types and
source-owned binding/event/action/condition contracts, and changing only
the factory module refreshes the actual dependent document facts.

The separate integration evidence must still qualify the real .tdialogue
source admission, source-map positions, editor facts, CLI emission and stock
runtime behaviors on migrated dialogue example projects.

## Borrowed input compatibility

The ordinary generated definitions use the shared trusted
[Readonly projection](../readonly/README.md) for runtime inputs that are
copied/read rather than mutated: options, document/node inputs, reveal
presentation views, template callback results and context/local replacements.
Actual anonymous inferred facts with absent optional members and reused
options remain assignable. Named expression maps retain precise typed
members; they are no longer an opaque relational slot. Runtime output
records retain their normal owned shapes. Context players with no action
registry have an exact checkpoint type without the settled-action field,
so the authored Save schema can consume the actual checkpoint. The runtime's
injected Save backend also has its real optional primary/error return
contracts.

The actual native read-views.luau proof checks inferred optional facts,
reused options, no-action checkpoint, injected backend, imported
programmatic typed node dictionaries, reveal snapshots and unannotated
template callback body parameters.

## Authored DSL editor registry facts

A .tdialogue editor cursor is not a cursor into generated Luau. The shared
recovery header parser resolves the actual imported module through the
project's existing cached module path index, even when later dialogue text
is unfinished. The explicit dialogue-registry operation on that checked
module reads its actual return TypeId: a tagged context/event/action
definition or a finite checked character record. There is no synthetic
placeholder document, ordinary expression inference in a domain index, or
second general-purpose resolver. Ordinary cursor requests still use the same
upstream Frontend.

The native query retains actual registry identity and nested schema field
names/types/optionality, actual event/action payload keys and fields, and
valid character/expression records. Save's actual schema construction
preserves source property/module provenance onto the payload TypeIds.
Character declaration and expression source key spans survive module
re-exports. Static preview names and portraits are obtained only from
actual source-owned literal table initializers or actual singleton types.
Dynamic expressions stay unavailable as static values; host Lua never
executes. Explicit query facts are cached per checked module; a dirty module
invalidates only its captured registry, and a warm query doesn't repeat the
capture.

The owned Rust DTO checks every bound and original span against the same
snapshot. The existing independent source grammar supplies flow tokens,
context paths, binding placeholders, expression attachment, rich-text
markup and source-only voice cue identities. The latter are indexed by
effective VFS source version, without running the language frontend.
Completion/hover/navigation, strict flow rename, source previews and the
read-only API/MCP route consume these shared facts. Explicit localization
text IDs continue to use the separate I18n catalog/use index; the
project-only I18n use query is admitted on a checked dialogue-interface
entry, but an ordinary generated cursor remains forbidden.

Reproduce the direct production adapter provenance and overlay controls:

```sh
D=internal/luau-migration-evidence
python3 scripts/luau-migration/domains/dialogue/verify_registry.py \
  --library "$D/m2/native-libs/libtua_luau_spike.dylib" \
  --evidence "$D/m6/dialogue-readonly-proof/registry-repro.json"
python3 scripts/luau-migration/domains/dialogue/verify_editor.py \
  --tua target/release/tua \
  --evidence "$D/m6/dialogue-readonly-proof/editor-repro"
```

The original project benchmark benchmarks/dialogue/editor.js now runs
its same five fresh servers and 50 unsaved imported character edits
against the adopted fixture. Native capture proof observes actual
character declaration/expression origins, literal preview fields, tagged
context/event/action contracts, exact schema identifier source spans,
warm zero checks/no recapture, and only the actual dirty dependency plus
its forwarding consumer after an edit. Protocol measurements are not
visible editor rendering latency.

Final actual release qualification also covers the complete authored domain
LSP/API/MCP route: direct/re-exported context and event payload field origins,
character expression metadata, flow-label rename and conflict rejection,
source-only voice references, rich-format actions, localization ID references
and rename, mock-preview data, Unicode positions and incomplete imported
character overlays. Recovery document links retain actual resolved header
imports; a mismatched directive cannot publish a registry of the wrong kind.
An authored placeholder still navigates to its authored binding when its
context import is invalid. The verified CLI does not execute project modules
for any of these requests.

The copied DialogueArguments scalar map additionally needs a narrow native
leaf check: the pinned ordinary contextual dictionary call can publish
its expected indexer before validating an invalid inline named value.
NewPlayer uses that actual resolved host alias's value TypeId and the
checked authored literal/record/indexer facts, across the plain and
registry-bound constructors and their aliases/imports. Ordinary arity,
key and options-shape checking remains enabled; no generic dictionary
solver rule changes. The focused fixtures retain valid inferred scalar maps,
nil/omitted map options, cross-module forwarding and unrelated same-name
bindings, and reject non-scalar nested record/nil values and numeric keys.
The frozen legacy contract likewise rejects explicitly nil map values.
