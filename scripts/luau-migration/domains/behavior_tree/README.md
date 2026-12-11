# BehaviorTree actor/runner qualification

The trusted native behavior-tree helpers preserve the existing ordinary
runtime ABI and the documented typed-leaf actor contract. A typed action,
condition or lifecycle callback supplies its actual upstream actor TypeId;
no authored callbacks or project Lua are run. The implementation is
`analyzer/behavior_magic.hpp` and the ordinary public declarations are
`vendor/runtime/tuabehavior.contract.d.luau`. The trusted runtime module
`tuabehavior` has the same callable method table as the implicit
`BehaviorTree` global; its actual resolved function TypeIds carry the native
contextual rules.

Concrete node types carry the actor TypeId in checker-only metadata. Their
literal kind and actual immutable runtime fields, including typed callbacks
and child collections, preserve heterogeneous node identity through ordinary
Luau array inference and imports. There are no added runtime witness fields.
Composite and decorator operations reuse the actual child TypeIds, selecting
one common actor contract. Mixed incompatible actors are diagnosed using
upstream subtype operations rather than widened into a union. Context-free
waits and genuinely dynamic leaves remain the documented dynamic boundary.
A generic native `BehaviorDefinition<C>` and `BehaviorRunner<C>` preserve
the exact context type through instance creation, setRoot checks, runner
context, and result status union. A context-free definition can additionally
retain the actual instance argument's known type in its runner without
requiring an annotation.

The existing trusted ordered-argument and contextual-reference-retention
mechanisms are sufficient for lifecycle sibling context. The raw inline
tick/exit lambda parameters receive the actual actor supplied by a typed
enter callback (including a named imported callback), before their bodies
solve. The ordinary upstream checker receives exact dt:number/reason:string,
status literal union or boolean return constraints. No additional upstream
patch, flags, or second solver are required. Actual callback signatures and
the exact actor type remain in the native node's owned type graph; after the
ordinary final checker resets relational argument expectations, a bounded
restoration on the freshly checked module restores the real expected
callback TypeIds for native editor queries. It covers direct and nested
leaf calls without allocating new type graphs.

Known malformed node arrays, incompatible callback actors, wrong condition
or status returns, wrong receiver/instance context, callback callability,
required result and numeric wait/repeat parameters use actual native
diagnostics. The relational constructor slots are validated using resolved
operand TypeIds rather than a mutable-array invariant declaration that
would reject a valid heterogeneous collection. Broad dynamic behavior is
limited to the already documented unconstrained callbacks and computed
inputs. Named action callbacks returning a generally inferred string
instead of the status union are already rejected by the frozen legacy
checker (verified baseline); this migration does not add a requirement to
annotate inline action returns. Inline authoring remains annotation-free
for statuses and callback timing, and typed lifecycle siblings infer their
actor without additional annotations.

## Reproduce

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m2/game-catalogs/behavior-tree/repro
python3 scripts/luau-migration/domains/behavior_tree/verify.py \
  --deps "$D" --native-libs "$D/build/luau" --evidence "$E" \
  --upstream-unit-libs "$D/build/luau" --jobs 2
```

The exact final solver is the already qualified state-machine fourth pin:
[retained-context proof](../state_machine/README.md). The same exact upstream
4,481 tests / 29,347 assertions passed with that pin, with zero failures and
skips.

Actual standalone Frontend controls:

- typed Actor condition/action through sequence/reactive selector,
  repeat/invert, wait and context-free leaves: health:number,
  label:string, dt:number, runner.context:Actor, exact
  `"failure" | "running" | "success"` result, zero errors;
- explicit canonical imported helper, annotated lifecycle enter plus
  unannotated tick/exit: contextual health:number, label:string,
  dt:number, reason:string, typed runner, zero errors;
- fully dynamic callback retains its documented dynamic actor, while runner
  gets the actual known instance argument fields and exact status;
- ECS combination: typed Brain actor and `BehaviorRunner<Actor>` alias in
  existing schema-string component declaration, annotation-free system
  callback retains brain.context.health:number, dt:number,
  brain.runner.context.label:string, exact status; no errors;
- incompatible leaf/lifecycle/instance/setRoot actor contexts, wrong
  status, malformed child arrays/options and callbacks diagnosed;
- lexical shadow is unaffected;
- retained Frontend importing a heterogeneous node array; edit only the
  provider actor health number→string. Importer's runner context changes
  to string, original argument/assignment errors follow;
- retained Frontend importing named lifecycle callback; edit only the
  typed provider actor health number→string. Unannotated tick body and
  returned runner both change to string, arithmetic and instance argument
  diagnostics follow, with no source rewriting or second type checker.

All fourteen authored Luau source fixtures passed the shared adopted
formatter and `fmt --check`. This is the actual native static contract
qualification, not a proof of every preview, runtime inspector, LSP/API/MCP,
or game example acceptance gate. Existing runtime behavior remains in the
unchanged optional `tuabehavior.lua` module.
