# Trusted deep erased borrowed views

The adopted `Readonly<T>` type uses Luau's native TypeFun and
TypeFunctionInstanceType representation, not an authored or executable
user-defined type function. `readonly_magic.hpp` projects the actual checked
TypeIds in the active arena, memoizes recursive records, retains read-only
properties and precise nested index values, preserves scalar/function types
and domain identity, and defers generic leaves until the ordinary solver
instantiates them. The source function aliases erase in normal Luau lowering:
there is no runtime copy, freeze, proxy, or mutation of an original owner.

Pinned Luau 54a2ea00831df4c791e6cfc896a98da75d1ae126 has a single read/write
TableIndexer, invariant indexer subtyping, and a generic-in-own-scope
approximation. Merely making named properties read-only does not preserve
borrowed arrays. The exact patch has three narrow parts:

* In Subtyping, a **trusted marker** on the target indexer permits
  contravariant key/covariant readable value checks. A marked source cannot
  satisfy a writable indexer or writable property supplied by an indexer.
  Every actual named member of a finite record must satisfy a borrowed
  dictionary; the source record is not generalized. An unreduced
  `Readonly<T>` generic must not be reduced to `never` or escape to an
  unborrowed generic in its declaration. An independently mapped callee
  generic may bind to the whole borrowed value (not the underlying unborrowed
  type), preserving generic identity wrappers without losing the restriction.
* In Unifier2, the trusted unresolved borrowed generic leaf supplies ordinary
  generic bounds and the marked indexer has the corresponding variance.
  This extends the separately tested late generic-bound patch and changes no
  unmarked generic or ordinary table path.
* In ConstraintGenerator, a local's resolved annotated borrowed shape
  survives reassignment instead of publishing the mutable RHS type.
  The original RHS subtype check remains. A bounded traversal of actual type
  aliases (including pending expansions) establishes this condition, not the
  textual name of a variable.

The trusted native iterator hooks recognize only actual resolved global
`ipairs`, `pairs` and `next` on borrowed values and preserve their returned
iterator, state, key and nested item identities. Other calls retain ordinary
upstream behavior. The incremental postcheck uses the actual retained
receiver TypeIds and resolved mutator identities, including aliases, to reject
writes through indexers and table operations that the pinned indexer cannot
express as readonly. Named read-only fields retain upstream checking. A
source with no actual readonly values or reserved alias declarations skips
the visitor, and warm queries do not repeat it. Explicit `any` is the
documented dynamic trust boundary. Bounds are explicit (8192 projected
nodes, 128 traversal depth, 131072 visited source nodes); exhaustion diagnoses
rather than silently weakening a contract.

The pinned source materializer verifies all exact input and output bytes
before the normal Luau.Analysis target substitutes these translation units.

| Input | SHA-256 |
| --- | --- |
| Patch | `15cd1ccbb97482cd775d05c4996322fa022164c55911251622006b6ae28ce253` |
| Prepared Subtyping.cpp | `eea941aee42f802d79c943938a31c12fcbb4bdc3c469ed74eb44845cc8661f1b` |
| Prepared Unifier2.cpp | `17db6b5121c2b2575fc05c6d2fcec364c2fa6e5079efd38cfbdc908cd56b3be4` |
| Prepared ConstraintGenerator.cpp | `f6bcaeb31a8677b0e6ced885b10a64c2885bba9576de1ef05b686125ec462d19` |

The same 88 upstream UnitTest translation units were linked against the
prior production baseline and all three readonly-marked changes:
**4481/4481 tests, 29347/29347 assertions, zero failures or skips** in both.
The same exact units were also linked against the final cumulative production
static archive with all contextual and borrowed-view patches; that aggregate
passed the identical 4481/29347 counts (unit-production.log).
Actual native fixtures prove deep typed iteration, source and re-exported
module interfaces, generic first/identity, nested and compound writes,
unsafe mutable generic escapes, reassigned declared borrowed views,
resolved mutator aliases, and the reserved type alias.

Reproduce against the previously prepared base before the readonly patch:

```sh
D=internal/luau-migration-evidence
python3 scripts/luau-migration/domains/readonly/verify.py \
  --deps "$D/m1/deps" \
  --native-libs "$D/m2/native-libs" \
  --context "$D/m2/native-build/context" \
  --evidence "$D/m6/readonly-proof/repro" \
  --unit-objects "$D/m2/game-catalogs/pool-order/upstream-tests/build/CMakeFiles/unit-objects.dir" \
  --codegen "$D/m1/deps/build/luau/libLuau.CodeGen.a"
python3 scripts/luau-migration/domains/readonly/verify_adapter.py \
  --library "$D/m2/native-libs/libtua_luau_spike.dylib" \
  --evidence "$D/m6/readonly-proof/repro-adapter.json"
```

The direct production session confirms a clean imported view and sealed
nested record, warm zero checked modules, only the edited consumer checked
after a write/escape edit, and identical warm diagnostics. The production
fixture omits Luau-only `table.clear` on stock targets; the upstream isolated
control qualifies its mutator guard separately.

The resolved stock reader hooks additionally preserve the frozen legacy
baseline's legitimate readonly `table.concat`, `rawget`, `unpack` and
`table.move` with a distinct mutable destination. Concatenation validates
actual string/number elements and ordinary arguments. Raw reads retain
nullable actual element/member types, and unpack retains the actual borrowed
element pack. A move into a mutable collection checks the read-only nested
element against that destination's element type, preventing mutable alias
escape; moving without a distinct writable destination remains a mutation.
These hooks delegate all ordinary/nonborrowed calls to the original upstream
function. They run only for resolved stock binding identities; target
availability remains the measured runtime policy's responsibility.


An inferred mutable owner remains mutable: once upstream seals its exact
table shape, the trusted borrow reduction must not wait forever for a stale
property-assignment counter. Writes to existing fields retain ordinary
upstream type-checking and newly inferred fields are preserved; only the
borrowed view forbids writes. The reducer still waits for unresolved
properties on unsealed/free tables.

The final generic-wrapper/owner audit qualified inferred owners with nested
writes, inferred shape growth, forwarding a deferred generic borrow through
an independent ordinary generic identity, and six invalid write/escape
controls (including both the same generic and an unrelated declaration-owned
generic). Owner field type mismatch and borrowed mutation remain errors.
All earlier fixture counts are unchanged. Re-linking the same 88 upstream unit
objects with the exact cumulative archive and revised Subtyping.cpp passed
4481/4481 tests and 29347/29347 assertions again. The seven added authored fixture files pass actual adopted fmt and
fmt --check, including imported generic forwarding with a dependent write/
escape overlay. The stock CLI verifier executes borrowed owner identity,
generic forwarding and reader fixtures under both PUC Lua 5.1 and linked
LuaJIT, omitting table.move only on the measured unavailable PUC target:

    python3 scripts/luau-migration/domains/readonly/verify_cli.py \
      --tua target/release/tua --lua51 /path/to/lua5.1 \
      --luajit /path/to/luajit --evidence internal/readonly-cli
