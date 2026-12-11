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
