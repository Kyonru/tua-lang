# State-machine static configuration and callback context

`analyzer/state_machine_magic.hpp` is a trusted native contract attached to
the actual resolved `stateMachine` function TypeId, including aliases and
the canonical runtime module's `.create` member. The runtime's exported
dot-call methods also forward the actual typed instance method argument and
return packs, so `Runtime.can(machine, "event")` has the same exact event
constraint and nullable state result as `machine:can("event")`. No authored project Lua
runs. The analysis-only public runtime declarations are in
`vendor/runtime/tuastatemachine.contract.d.luau`. Static direct configuration
literals supply exact state/event names, including wildcard and multi-source
routes, with original literal locations. The native checker constructs the
actual specialized recursive machine TypeId: current state/event literal
unions, event methods, typed state/event method arguments, nullable
destination and pending event, constants and optional named callbacks.
The runtime accepts arbitrary payload values beyond the standard callback
arguments; those remain the documented dynamic boundary. Computed
configuration retains the documented ordinary string-name machine surface
rather than inventing unknown event names.

The native early context binds the actual raw lambda signature parameters
to the exact machine/event/state TypeIds. This works for callback-before-
events option order, nested body calls, comparisons/refinements, unused
standard parameters, explicit typed annotations, and the actual imported
constructor. Ordinary upstream checks the body. The allowed first return
is the exact boolean/async/nil union. A variadic pack of that union permits
the runtime's valid implicit no-value return; a single `T?` result in the
pinned V2 checker still requires one return value on all codepaths. This
is actual native type context, **not diagnostic suppression**. An authored
multi-expression return preserves ordinary result inference and validates
the actual first result (the runtime discards extras).

The ordinary read-only option/input signatures preserve known field
requirements. The relational events and callbacks slots of the constructor's
input are checked by a trusted native rule using actual operand TypeIds:
required event array, initial string, each named event entry's name/from/to
shape, callback keys, callable parameters/results and conflicts with
built-in members. This is necessary because Luau's mutable array indexer
comparison rejects a valid computed event record whose `from` field is
narrower than the declared string-or-array union, even when the other
properties are read-only. No broad `any` option fallback is used. Explicit
`StateMachineOptions` and `StateMachineEvent` aliases retain their ordinary
field types. Known invalid computed maps, incorrect arity, missing fields
and malformed map values remain diagnostics.

The actual specialized native type carries one checker-only callback-record
TypeId in its instantiation metadata. After Luau's ordinary final checker
restores the generic constructor argument expectation, `restoreExpectedTypes`
restores the same actual specialized record and its callback signature
TypeIds for the editor. It reuses ordinary expected option/entry alias types;
does not allocate new type graphs, run a second checker, rewrite source, or
fabricate completion strings. The bounded restoration runs only on freshly
checked modules that actually call a resolved constructor. Event properties
carry real module and original string-literal provenance across module
exports. Source-exact native definition/reference/rename and game previews
still need their complete public integration tests.

## Narrow fourth upstream patch

The preceding trusted ordered-context extension is not sufficient for
unconstrained/conditional-only lambda parameters. The pinned solver eagerly
generalizes free parameter TypeIds at the start of `run()` if it sees no
mutation references. The existing FunctionCheck reference tracker sees a
blocked generalized lambda result but does not traverse the raw
GeneralizationConstraint's signature. Thus raw contextual parameters can
become GenericType before the early hook runs, despite correct call-check
dependency ordering. A callback using `from == "closed"` and a conditional
return demonstrated this with a valid source and incorrect unknown body
types; an invalid arithmetic callback could otherwise produce generic
annotation advice instead of the real expected-union operator diagnostic.

The minimal additional patch in
`../../contextual_hook/upstream-54a2ea0-retained-context.patch`
adds reference retention inside the existing `initFreeTypeTracking` gate.
For an already resolved trusted ordered hook it visits exactly that hook's
raw lambda TypeIds. For a still-blocked callee (including imported/forwarded
factory values whose identity is not yet resolved), it conservatively uses
the existing blocked-literal visitor only for calls with a direct literal
table argument, and selects only actual raw GeneralizationConstraint
signatures. The exact unresolved-callee case is necessary for
`require("tuastatemachine").create`; limiting retention to already-resolved
markers leaves its conditional lambda parameters unknown. It adds the
existing call-check's mutation reference on the actual free parameter
TypeIds (at most 64 raw types and 64 parameters each), releasing the
reference with the same ordinary mechanism when the gate dispatches.
Already-resolved ordinary functions, nonliteral argument expressions,
ordinary type unification, generalization, body checking and checker
diagnostics are unchanged; unresolved ordinary functions retain the same
existing expected-context gate and receive no trusted specialization.
The hook still accepts only the resolved host identity, not function name
spelling. This is one solver with bounded reference ordering, not a second
general-purpose engine or a flag-wide change.

The preceding contextual/ordered/required-operands pins and their
standalone reproduction remain immutable. The additional patch SHA-256 is
`8caa338a5abc0fdbe75111beb797207ab0314d13fa661d814f2b99deb0095e9e`;
the final exact ConstraintSolver.cpp SHA-256 is
`5313448f4d15f79df74922c8aec517e8b69fcebd2a14029c539328e6b41b4418`.
The previous expected-argument and ordered-argument headers are unchanged.
`prepare_retained_context.py` validates prior source/header hashes, patch
and exact output; native CMake compiles the verified source in the single
Luau.Analysis target.

The exact pinned upstream revision
`54a2ea00831df4c791e6cfc896a98da75d1ae126` UnitTest suite was relinked using
the same 88 test translation-unit objects as the previous unmodified and
patched controls. **4,481/4,481 tests and 29,347/29,347 assertions passed,
with zero failures/skips**. Raw evidence:
`internal/luau-migration-evidence/m2/game-catalogs/state-machine/reftrack/unit-reftrack.log`.

## Reproduce

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m2/game-catalogs/state-machine/repro
python3 scripts/luau-migration/domains/state_machine/verify.py \
  --deps "$D" --native-libs "$D/build/luau" --evidence "$E" \
  --upstream-unit-libs "$D/build/luau" --jobs 2
```

The native controls verify exact `self.current`, `event`, `from`, `to`,
nullable `can` destination, literal `ASYNC` and generated event methods,
including callbacks supplied before their event table. Conditional guards
with implicit no-value return are annotation-free and precise for both
global and explicitly imported constructor. Explicit historical
`StateMachine` receiver annotations are accepted, as are named/literal
payload forms, valid computed configs, and lexical shadows. Negative
fixtures verify wrong callback names/parameters/result and body operators,
unknown event/member/state names, reserved member conflict, invalid option
record/arity/event entry and noncallable computed callbacks. The actual
callback-record expected type contains all derived callback names.

A retained Frontend checks an importer: `current = "idle" | "running"`,
the `start` method's actual property origin is the quoted source literal
in `machine.luau`. Editing only that imported configuration changes the
actual current union to `"idle" | "playing"` and rejects the original
`can("start")` and `:start()` uses, without a second general checker.

The 16 authored Luau fixtures pass the shared adopted formatter and
`fmt --check`. This native qualification does not establish the full
runtime static preview/inspector combination, callback-name snippets,
project package/CLI/LSP/API/MCP qualification, or every editor scenario.
These are separate migration gates. No fixture is executed by the analyzer.
