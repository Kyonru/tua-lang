# Factory-derived ObjectPool context

The previous Tua contract infers an object's payload from `options.create` and
uses that contract for unannotated `reset` and `dispose` siblings. The adopted
Luau implementation must preserve this, not just the return type of
`pool:acquire()`. See [object pooling](../../../../docs/object-pooling.md).

## Rejected and qualified alternatives

Ordinary Luau generics preserve `acquire`'s return shape, but at this pin the
nested lifecycle lambdas are already generalized when the early function
context hook is reached; their parameter's fields become unrelated
`unknown` values. Enabling the unpublished upstream nested-lambda
constraint flag did not solve the factory-to-sibling dependency; linking
prospective free return-pack elements produced additional unknown results.
Neither flag nor a broad dependency update is used.

The small trusted `MagicFunctionOrderedArguments` extension is attached to
the actual resolved ObjectPool function, not a project name spelling. Before
the existing literal-block scan, it permits the independent factory's
argument-region constraints to precede this call-check gate and leaves
unannotated lifecycle lambdas' raw signatures deferred. Only dependency
edges from this particular call-check inside the selected argument regions
are released. Existing constraints inside the factory and all unrelated
dependency edges remain intact. The hook uses existing upstream function
and return TypeIds to bind the actual first formal parameters before their
body constraints solve. It never infers a factory expression itself.

Ordinary generic return inference remains upstream. A separate trusted
`typeCheck` hook checks the actual option record's required factory, actual
non-nil first return, and optional callback/initial values using the same
upstream subtype operation on resolved TypeIds. This is needed because the
pinned generic optional-record declaration itself incorrectly rejects omitted
optional options. It is not a permissive generic-table fallback; locations
are anchored to the relevant original field expressions. Factory shapes,
and errors inside reset/dispose, remain actual upstream checker results.

The implementation is `../../analyzer/pool_magic.hpp`, with the additional
patch `../../contextual_hook/upstream-54a2ea0-ordered.patch` applied over the
existing M1 exact contextual solver. `prepare_ordered.py` verifies each
input and output SHA-256 and never modifies downloaded upstream sources.
CMake integrates the exact copied source into the one Luau.Analysis library.
Only the trusted function marker can enable the ordering. Argument hints
are bounded (64 regions/lambdas and 4096 current call-check dependents); an
exceeded bound emits an explicit qualification diagnostic.

## Reproduce

The standalone probe uses the already-pinned static archives; it does not
execute any authored fixture. With the M1 archives/build already downloaded:

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m2/game-catalogs/pool-order
python3 scripts/luau-migration/domains/object_pool/verify.py \
  --deps "$D" --native-libs "$D/build/luau" \
  --upstream-unit-libs "$D/build/luau" --evidence "$E" --jobs 2
```

This checks inline factory/reset/dispose, method-produced factory values,
constructor aliases and callback-first option order, omitted optional fields,
wrong field assignment and missing field, mismatched callback/value types,
invalid optional/factory options and a shadowed constructor. A retained
Frontend checks a cross-file imported factory, then dirties only the changed
factory's source. Both callback and acquired `hp` are initially number,
then string after the edit; two original authored type errors follow the
change. No authored source rewriting or runtime execution occurs.

The upstream control compiles all 88 source files from the pin's actual
`Luau.UnitTest` target once, then links the unmodified baseline and ordered
solver variant from the same test objects and pinned archives. Both passed
4,481/4,481 test cases and 29,347/29,347 assertions, with no skipped tests.
Research linking the isolated solver object is not the production archive
composition; the latter uses a verified single CMake source replacement.

The production core test exercises the generated ObjectPool declaration,
canonical explicit runtime require, actual VFS revision and cross-module
type propagation. This covers the ordinary lifecycle/context contract, not
the later object-pool graph, lifetime analysis, editor preview, real game
performance or all dynamic/malformed authoring cases. Those remain the
game-domain milestone gates. The source fixtures passed the adopted Tua
formatter and `fmt --check`; the definition-only host declaration is loaded
through Luau's actual definition parser.

The separate later [Save required-operands extension](../save/README.md)
builds on this exact ordered patch without changing the previous qualified
materialization or standalone ObjectPool reproduction.

## Shared lifecycle and ECS Explorer facts

The adopted native path attaches metadata-only lifecycle markers to the
actual generic ObjectPool alias and the constructor's actual instantiated
return declaration. This identity survives upstream cloning, unlike
comparing method-name spellings or structural table labels. Source-bound
local declarations and immutable aliases identify separate pool instances;
the same method extracted into a local can be associated with its explicit
receiver. Visibility of a later release is a conservative authored
same-file observation, not execution or a full ownership proof. An actual
typed ECS add call can name the receiving component in TL5007. A release
into another pool does not suppress that warning. The Explorer and CLI/LSP
diagnostics use the identical retained authored fact; inactive views need
not run a project graph scan on every edit.

The source-backed ECS collector uses the actual trusted component/system,
query and reader call markers. Upstream component type identity retains its
source module and location through imported interfaces and re-exports,
including known authored component names with omitted/dynamic schemas
(the existing unknown payload boundary is retained). Exact literal fields,
callback parameter binding identities, read/write/filter/unknown access,
query order, wide-query allocation hints, per-callback source allocation
and actual resource constructor markers supply the existing presentation
model. Disconnected relevant graph roots are included on explicit requests;
ordinary disconnected modules are not checked for the graph. Changed
source and actual checked-module invalidation update only relevant retained
facts. Warm graph requests perform zero checks and captures.

The integrated retained v2 graph/lifecycle report on final native-05 is
`dd081e4208d7ca65bcfcc238b90f4b167900d8025b63657a8d398cddbf3786d6`.
Actual release-03 CLI formatting/check/build, LSP graph/navigation/overlay
and stock PUC Lua5.1/LuaJIT pool behavior report
`c34b8d3dda997ff6e9fd658406517115c3a51c578fdc08b36840b8960e5a67d4`.
The later schema-less/dynamic imported component control retains actual
mixed typed callback precision and rejects unknown payload as number,
rather than manufacturing a fallback type.

The option schema editor route resolves actual checked inline or immutable
local configuration fields, supplies their actual upstream type labels, and
opens a read-only page generated from the same generic standard Luau host
definition. The explicit constructor wrapper assist requires repeated
resolved zero-argument function calls on the same source-owned receiver;
only a direct safe local declaration is offered as an edit. It is an
advisory two-edit action, not a fabricated diagnostic or a fix-all.
Shadowed host helper and unmatched ordinary constructors are not offered.
Final native-05 schema/wrapper/unknown boundary report
`fb5ab43cedb2a7ff05ff339ce842650d2138768897e9c5d12d9fa24278500aa0`.

Reproduce the actual integrated proofs with the pinned native library and
generated definitions, then optionally the matching adopted CLI:

```sh
e=internal/luau-migration-evidence
python3 scripts/luau-migration/domains/object_pool/verify_graph.py \
  --library "$e/m2/native-libs/libtua_luau_spike.dylib" \
  --definitions "$e/m5/fifth-generated-host.d.luau" \
  --tua target/release/tua \
  --lua51 "$e/m0/projects/deps/lua-5.1.5/src/lua" \
  --luajit "$e/m0/projects/luajit-runner" \
  --out "$e/m5/game-graph-new"
python3 scripts/luau-migration/domains/object_pool/verify_editor.py \
  --library "$e/m2/native-libs/libtua_luau_spike.dylib" \
  --definitions "$e/m5/fifth-generated-host.d.luau" \
  --tua target/release/tua --out "$e/m5/pool-editor-new"
```

Final matching release-05b graph/diagnostic/source-navigation/overlay and
stock PUC Lua5.1/LuaJIT proof
`0aa3052ab01eb878db81845dede9bdb7ed6abc245460b63ba959cae03872e89f`.
Actual fixed-schema hover/definition, generic generated read-only document,
LSP/API and MCP advisory two-edit preview, no mutation by transport and
explicitly applied inert fixture formatter/check/build proof
`8bf9de1d0589415975789519f0c1bcce18ebf9904be7887cf180a71723755613`.

The canonical Starfall fixture illustrates the intentionally conservative
ownership boundary. Its acquired meteor crosses function boundaries through
a mutable collection. The legacy same-spelling release heuristic hid this
advisory; the actual lexical binding check does not claim a proof that a later
same-named loop variable is the acquired object. The clean candidate check
succeeds with TL5007; the source's established cleanup route is the existing
documented case for an exact-code ownership-transfer suppression. The
migrated fixture deliberately retains the visible warning rather than
changing its diagnostics merely to pass a comparison.

The final release-06 rerun passed the actual native and all transport/runtime
regressions (graph `2819a1a0d7e5d61b955275146b35b363d3206cda8aeb66bed05da320ab0622e6`,
schema/editor `393fcf2a34d50270974b11fc2e41c55bb0e42a7446fdb138de69c7edc6e40780`).
The locally installed macOS ARM64 VSIX
`68acaaa97cdd13acb16b795a1fc2ef7825d3cb7a8c6f03273e28a9eebac449d8`
also passed the actual graphical adopted fixture (log
`306d2aff6ae0e5295765b55f40f9a7915fe2526ebaa8b1f5138cebdf7da393e9`):
both real extension commands displayed checked graph content in rendered
webviews, navigated to the exact imported component and pool declaration,
and the unsaved release removed the warning and updated the rendered
insight counter. The source file on disk remained unchanged. The test
explicitly selects the Pools tab before its declaration Source action:
a warning initially selects Insights, whose distinct Source action
correctly navigates the acquisition. This is graphical functional evidence
for the two views, not a visible latency benchmark or a platform-wide gate.
