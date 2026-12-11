# Save schema and contextual callback qualification

This is the M5 trusted extension of the one pinned upstream Luau checker,
not a second analyzer for ordinary source expressions. The public descriptor,
shape, contract, issue, binding and options method signatures are supplied by
`vendor/runtime/tuasave.contract.d.luau`. The existing immutable Save catalog
in `tua-core/src/save.rs` is the ordinary public contract reference; a drift
test checks the generated declaration's public method/field set and issue
types. The actual dependent schema relationships cannot be expressed in those
ordinary signatures alone. The resolved trusted builder functions carry native
magic, not name-based rewriting. Shadowed local values receive ordinary Luau
semantics.

`analyzer/save_magic.hpp` carries actual upstream payload TypeIds in the
trusted schema descriptor's generic instantiation and private checker tags.
Scalar, array, record, optional and enum descriptors derive payload from the
actual argument TypeIds. The authored literal enum list additionally supplies
its exact string singleton union. Unknown runtime-computed enum strings remain
string-valued, as documented. Missing defaults and root/child-kind facts are
carried with the descriptor across imports. Shape/contract result types use
upstream generic alias substitution and retain the actual snapshot TypeId.
Known snapshots are validated as closed JSON record/array contracts using
upstream subtype checks, including literal enum membership, required/extra
fields, and explicitly valid empty array values. Load, issue, defaults, copy,
save, binding and recovery actions retain their ordinary native type contracts.

The early contextual hook supplies exact current/historical snapshot types to
inline migration arguments/returns and exact Store state plus contract
snapshot types to bind selectors. It binds only the actual upstream raw
callback signatures and uses upstream literal context propagation on returned
expressions. The ordinary upstream body checker handles operators, accesses
and assignments; named/imported callbacks retain actual function TypeIds and
are checked against their resolved historical input and current output. Absent
history supplies the documented old-payload `any`; an explicitly invalid
historical descriptor instead produces a diagnostic and unknown input. Computed
maps lack a source-static per-version association, but their known indexer
key and value types are checked. This is not an unqualified known-type fallback.
No authored source or Lua runtime is executed, no source text is rewritten, no
second whole-project type check is introduced.

## Narrow required-operands extension

The ObjectPool ordered-argument mechanism was sufficient for one independent
factory and contextual sibling callback. Two additional cases are necessary
for Save: nested descriptor builders inside an ordinary option record whose
types await that parent call-check, and a nonliteral Store operand whose
actual TypeId is still blocked before a nested selector lambda. In the
unextended ordered solver the callback body may solve without its schema/state
context (or the nested schema builder may be caught in a cycle). Replacing
generic signatures with permissive callback parameters would lose the required
precision.

The separate five-line solver/header adjustment in
`../../contextual_hook/upstream-54a2ea0-required-operands.patch`
lets a *trusted* ordered rule declare independent-only regions and the actual
nonliteral operand TypeIds it requires to settle. The existing bounded
current-call dependency release remains unchanged. Only additional TypeIds
that are still blocked are inserted into the existing blocked argument list.
The mechanism retains the previous caps (64 independent regions / callback
types / required operands, 4,096 current dependents). Ordinary functions have
no ordered hook and take the unchanged solver path.

The original source and the previous M1 and ObjectPool intermediates remain
immutable. Exact SHA-256s after the previously qualified ordered patch:

- additional patch:
  `44cef3a5ba73c4aeee0736da295d1f863d164e5d60a78b414cc558a014468f92`
- final ConstraintSolver.cpp:
  `a70f8226a203b315424ae0cf360add9126e7ef79e99dbf34f41e84ddf22693bb`
- final MagicFunctionOrderedArguments.h:
  `97074be4cbc04ded1ed3a5c4deea2d05e6d056b8d055d04f38ae535df42bcb91`

`prepare_required_operands.py` validates all inputs, patch and outputs; native
CMake builds the verified copied source within the single analysis target.
On the exact upstream revision `54a2ea00831df4c791e6cfc896a98da75d1ae126`,
the same 88 upstream UnitTest translation-unit objects that passed both
unmodified and previous ordered solver tests were relinked with this final
solver source. **4,481/4,481 tests and 29,347/29,347 assertions passed,
zero failures/skips**. Raw log:
`internal/luau-migration-evidence/m2/game-catalogs/save/order2/ordered2-unit.log`.
No upstream version change, global fast flag workaround, or ordinary language
inference modification was required.

## Reproduce the native controls

With the previously verified offline M1 dependency archives:

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m2/game-catalogs/save/repro
python3 scripts/luau-migration/domains/save/verify.py \
  --deps "$D" --native-libs "$D/build/luau" --evidence "$E" \
  --upstream-unit-libs "$D/build/luau" --jobs 2
```

The standalone actual Frontend checks:

- imported nested record/array/optional/enum schema: `score:number`,
  `mode:"ready" | "waiting"`, `note:string?`, array element `id:string`,
  `count:number`, `issue.code:string`; zero diagnostics;
- inline migrations before the schema option: historical `old.points:number`,
  absent historical `old.score:any`; literal enum and empty array returns,
  Store `state.temp:number`, exact selected profile; zero diagnostics;
- importing a separately declared contract and binding a local Store retains
  the exact snapshot/selector types with zero diagnostics;
- wrong enum members, missing/extra fields, wrong historical/selector
  assignments and snapshot return, invalid slot and missing migration are
  actual original-span diagnostics;
- invalid schema descriptors/defaults/root shape/optional array and literal
  duplicate enum entries are diagnosed; a non-table migration map and
  explicitly invalid historical entry are diagnosed rather than silently
  broadening historical callback input;
- retained Frontend: edit only the imported historical schema from number to
  string; the unannotated inline old payload changes from number to string,
  arithmetic and a formerly valid named migration become errors. The current
  snapshot remains number-valued.

All 11 authored Luau source fixtures passed the adopted formatter and
`fmt --check`. The ancillary definition-only interface is loaded by the
actual pinned upstream definition parser, not emitted as runtime output.
The native research controls do not establish runtime persistence, real game
performance, every dynamic input, or full editor/tooling parity; those remain
separate milestone gates. Save's documented LÖVE disk/recovery behavior and
headless shape behavior still use the original runtime.
