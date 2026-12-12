# M1 native contextual argument extension experiment

This is an isolated research harness, not a dependency upgrade, a shipped
Luau replacement, or a claim of complete game-domain parity. It qualifies a
minimal way to preserve actual context inside Tua callbacks without rewriting
the author's source or maintaining a second language engine.

## Exact pins and scope

- Luau: `54a2ea00831df4c791e6cfc896a98da75d1ae126`
- luau-lsp: `cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`
- Native snapshot adapter baseline:
  `a60527314ba598d19c069b58bc2379ef66997dbb` (committed M1 slice).
- Luau source archive SHA-256:
  `574ce5c8cac019463d081464a2072f0d15542182b4e348ba29180a277c0438da`.
- Original `Analysis/src/ConstraintSolver.cpp` SHA-256:
  `c6b70dc949e2172b27724f04c5d9c5df3d5d1e6c4f5c442e970260ef64167fbe`.
- Patched solver source SHA-256:
  `67bf09bf3c4bf408c17f66b1d30b5e64c57654a3a860e27d217951ae462e25da`.
- Patch SHA-256:
  `734756358f2eea5f780df3c41628fe7235d040465d0b685739975dd244271c2c`.
- Host evidence: macOS arm64, C++17, upstream SolverV2.

The build verifies both source archives against the analyzer pins and every
extracted regular file against the archive. It reads the adapter baseline
from committed Git objects, copies the one affected upstream translation unit,
and applies the patches only in a fresh isolated directory. No upstream
checkout, installed library, or current production adapter is modified.

## Why another hook?

At this revision Luau's existing trusted `MagicFunction::infer` is invoked
from the function-call constraint, after the callback body is constrained.
`typeCheck` is also late. Both are useful, but neither alone gives a callback
its context before its own body is analyzed.

`ConstraintSolver::tryDispatch(FunctionCheckConstraint)` is the existing
bidirectional argument-checking stage. By then Luau has solved the function
and, for a literal component list, the relevant blocked operand types.
The patch adds **one optional secondary interface** on native magic objects,
`MagicFunctionExpectedArguments`. If the resolved function already has
magic attached and implements that interface, it may specialize the local
vector of expected argument types. Then the existing solver—not the host
extension—propagates context into its existing type constraints, whether
using the pinned legacy lambda binding path or the conditional
`LuauPushTypeConstraintLambdas3` push path.

The ordinary argument pack, type generic replacement maps, generic
instantiation, solver scheduling, and body checking are unchanged. Native
magic objects that do not implement this supplemental interface, including
upstream builtins, still receive the original expected types. The interface
does not add a field or virtual function to the existing `MagicFunction`
or `FunctionType` layout, does not change the C ABI, and needs only a
replacement `ConstraintSolver.o` for this experiment. It uses a guarded
C++ RTTI cross-cast, so a production build must use RTTI and a consistently
compiled/link-compatible C++ toolchain; it must not assume arbitrary binary
plugin compatibility. Tests on other host architectures and feature-flag
selections remain a shipping obligation.

In particular, the hook does not introduce a generic inference algorithm.
The host must supply appropriate resolved TypeIds from the active solver's
arenas/snapshot and must respect upstream generic/blocked-type and lifetime
rules. It cannot assume that arbitrary source expressions are solved early.
The existing function-check and callback-body dependencies are not changed.

## Domain proof

`contextual_magic.hpp` combines the already-qualified native ECS schema
magic with two additional domain relationships.

- **ECS system context:** resolve the ordered literal component list from
  the actual upstream AST operand type map. The previously qualified
  component hook stores the inferred payload on a trusted tagged type handle.
  The early hook reads each handle's payload TypeId, builds a callback type
  (entity ID, ordered payloads, dt), and supplies it to the ordinary Luau
  lambda context. This works with differently shaped components from a
  nested re-export and an aliased factory; it does not infer fields from
  callback usage. The late `typeCheck` delegates explicit callback
  compatibility to upstream `testIsSubtype`.
- **ECS query context:** the existing late `infer` facility suffices to
  construct a precise reusable query return type with `each` expecting
  (entity ID, ordered payloads). Ordinary upstream contextual inference
  handles the actual `each` body. The system's actual `query` member
  carries that same precise query type, not fake runtime properties.
- **Store watcher context:** ordinary generic Store creation infers the
  initializer's state shape; the watcher hook obtains the receiver's
  concrete state from its resolved getter return type, and the literal key's
  field TypeId. It provides the callback expectation (current field,
  previous field, entire state), preserving real upstream checking and
  body completion. The hook is attached both to the generic Store alias
  and to the actual specialized constructor return graph: persistence of
  definition-file types may create different native TypeIds. Native
  specialization survives instantiation, nested module exports, method
  extraction and alias calls. The late rule checks an explicit callback
  argument and diagnoses a nonexistent static key at the authored string.

No callback parameter or field types are inferred by Python or another type
engine, no authored cast or annotation is added, no hidden generated source
occurrence supplies hover information, no game code is executed, and these
paths do not trigger the domain projection prepass. The fixture has no
`any` convenience escape. The unspecialized declarations use `unknown`
as the pre-specialization slots; the tested static calls are replaced with
actual precise native expectations and checked. The negative unpatched
control is intentionally inaccurate, never a proposed runtime fallback.

This is a bounded feasibility proof (literal component list and keyed
record-state Store). It is not permission to leave known static calls
unspecialized. Complete dynamic/union Store keys, generic Store shapes,
computed/nonliteral component construction, schema diagnostics, return-wrapper
parity and all other domain contracts still need their existing production
gates. No new project-authored type-function/plugin execution was enabled.

## Reproduction

After the digest-checked analyzer build, with working directory at repository
root (paths under internal are ignored evidence):

```sh
deps=internal/luau-migration-evidence/m1/deps
work=internal/luau-migration-evidence/m1/contextual-hook-new
python3 scripts/luau-migration/contextual_hook/build.py \
  --deps "$deps" --work "$work" --upstream-tests --jobs 2
python3 scripts/luau-migration/contextual_hook/check.py \
  --library "$work/libcontext.dylib" \
  --unpatched "$work/libcontext_unpatched.dylib" \
  --output "$work/report.json"
```

On Linux use `.so` rather than `.dylib`; Linux and Windows are not
qualified by the recorded run. The test build compiles the pinned upstream
unit-test translation units once, then links two binaries against the same
archives, one unmodified and one with the modified solver object. Only the
native experiment process receives the new hook. The test driver executes
upstream-owned tests, not project source.

## Recorded results

- Unmodified upstream and patched upstream: **4,481/4,481 tests passed,
  29,347/29,347 assertions passed, zero skipped/failures** in each. Exact
  pinned test translation units; both linked against the same native
  archives. No broad modification to upstream inference (including the
  separate unresolved nil-first return inference issue).
- Native fixture: 18 exact body type queries; seven exact field completion
  sets; verified distinct Position/Velocity shapes and reverse query order;
  no diagnostics on valid input.
- Nine negative variants: wrong component fields/order, explicitly wrong
  system/query callback types, unknown Store key (exact authored literal
  span), invalid callback operation/state member, and wrong explicit Store
  callback parameter type. All are diagnosed by real upstream checking or the
  attached host key rule; alias/shadow behavior remains precise.
- Same adapter, host types, and fixture against unmodified upstream: nine
  **unexpected** body diagnostics, unknown ECS system params and Store
  callback params; the separately returned typed ECS query still works.
  Ordinary Luau and pre-existing native ECS requests produce equal complete
  responses on patched/unmodified builds.
- Retained Frontend session: warm query validates/checks zero modules;
  unsaved edit changes the Store score from number to string, dirties only
  state.luau, checks state/facade/main, retains four reachable modules,
  validates one authored module, and neither rebuilds Frontend nor computes
  projection. The unrelated module is not checked. Stale revision and
  pre-cancelled request rejected; recovery restores the prior precise query
  and source-position results with no remapping. Previous owned result is
  unchanged. Full latency/CPU/memory characterization belongs to EXT-08's
  matched performance harness rather than this small functional probe.

Unresolved editor details are not claimed: the adapter's upstream AstQuery
binding lookup returns no binding for some local-initializer callback uses
(e.g. first system callback and first stored unsubscribe). Binding and type
agreement is demonstrated in other callback scopes. The hook supplies a
singleton-union expected key type, but plain upstream autocomplete at the
tested string positions does not return Store key completions; M4/M5 must
complete the key-name completion/navigation and the other source-linked
domain editor requirements.

Local run evidence (not force-added):

- `internal/luau-migration-evidence/m1/contextual-hook/upstream-tests/{unmodified,patched}.log`
- `internal/luau-migration-evidence/m1/contextual-hook-repro-build.log`
- `internal/luau-migration-evidence/m1/contextual-hook-repro/report.json`

Reproduced libraries SHA-256 (host evidence, not distribution artifacts):
`39d0f806c70ab7372937d62287cdb5260bc402aad4f95d536c7911b518b2fb70`
patched;
`1e2025f56c4013d6eb60dd921f3154b31d76471c75122ff404591a5a249336ae`
unmodified.
