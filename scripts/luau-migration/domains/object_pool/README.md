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
