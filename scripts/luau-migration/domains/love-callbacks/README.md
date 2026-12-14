# LÖVE callback declaration context

The pinned solver already has a `PushFunctionTypeConstraint` for the
standard `function table.member(...)` declaration. It declines optional
function properties because it requires a bare function type. LÖVE's real
callbacks are optional: reading an unregistered callback may produce nil,
and assigning nil unregisters it. Simply declaring them non-null would
make that runtime contract incorrect.

The exact fourth-line extension
`upstream-54a2ea0-contextual-function-declaration.patch` reuses the existing
trusted contextual-assignment marker on a resolved optional callback.
Nothing changes for ordinary unmarked optional properties, including
same-name local shadows. The source AST, original body constraints and
ordinary function validation all remain upstream. Explicit callback
parameter annotations remain authoritative and checked by upstream.

The separate materializer checks all previous-stage inputs and the final
solver SHA256. The native host attaches the marker only to actual generated
LÖVE root optional function-valued properties.

Run the isolated control and marked proof:

```sh
python3 scripts/luau-migration/domains/love-callbacks/verify.py \
  --deps internal/luau-migration-evidence/m1/deps \
  --native-libs internal/luau-migration-evidence/m2/native-libs/static \
  --out internal/luau-migration-evidence/m5/love-callback-context/isolated
```

The unannotated callback uses/aliases acquire actual parameter types
(`number`, singleton key union). An explicit incorrect assignment inside
the callback is rejected, whereas the preceding unmarked declaration pin
inferred from that incorrect use. Same-name ordinary and shadow controls are
byte-identical. Fixtures are inert, parsed and checked only; no Lua runs.
The 88 previously compiled exact unmodified upstream unit source objects
were relinked with the qualified solver: **4,481/4,481 tests,
29,347/29,347 assertions**, same as prior stages. Actual production
integration tests are separate.
