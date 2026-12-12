# Input/Baton source-static names and return packs

The native Input implementation attaches only to the actual resolved
`input` constructor and the canonical `require("baton").new` function.
Its ordinary public aliases and explicit runtime module fields are in
`vendor/runtime/baton.contract.d.luau` (including Baton's metadata fields).
The runtime factory is unchanged: implicit source uses
`require("baton").new`, not a bundled callable replacement. The original
runtime can still be supplied by the project's canonical module override.

`analyzer/input_magic.hpp` constructs actual native instance types from
direct literal control and pair names, including exact method name unions
and source-backed named configuration records. Actual computed
configurations keep the documented generic string-name Input surface with
nullable second return. Source-static names do not depend on whether an
individual source row is computed. The actual receiver's metadata retains
the distinct control-name and pair-name singleton unions across module
exports, imports and aliases.

The pinned ordinary intersection-overload checker rejects valid literal
control/pair calls because overlapping overload parameters do not supply
the needed contextual singleton argument. A narrow trusted read hook uses
the actual receiver's known name TypeIds and the actual literal or
singleton-union argument. The result is the real upstream return pack:
one number for controls, two numbers for pairs, and number/optional number
for a mixed-name union. The ordinary native exact name/arity signature
still applies; unknown names are not accepted by a permissive overload.
The generated scalar/pair/union signature TypeIds remain available to the
upstream signature formatter through `editorSignature` without changing
the checker identity, creating fake overload labels, or rewriting source.

The native config validator checks the actual upstream operand types
and source-static literal facts: required maps, row/string/array shape,
four-direction pair values, conflicts with control names, known
pair references, literal or actual singleton source strings, and
deadzone bounds and optional scalar/joystick types. The relational
input slots are checked directly because ordinary mutable indexer and
optional-record subtyping can reject a valid computed config. Known
malformed values are diagnosed even for computed typed records; genuinely
dynamic strings and maps remain the documented runtime boundary.
The actual source values are validated against trusted aliases generated
from the existing LÖVE catalog enums; no duplicate manually maintained
keyboard/scancode/gamepad list is added.

LÖVE targets use the actual generated `Joystick` class. For ordinary
Lua/LuaJIT host-only checking, the optional joystick has the precise
structural methods used by the original Baton runtime
(`baton-joystick.contract.d.luau`). A documented LÖVE example also revealed
an existing catalog precision loss: `love.joystick.getJoysticks()` had been
a broad table rather than the stock LÖVE array of Joystick handles.
The isolated proof refines exactly that known API return to `{ Joystick }`
and requires production's generated catalog to do the same; the Input
validator is not weakened to accept unknown joysticks.

Finite source suggestions use actual generated prefixed singleton TypeIds
from the same LÖVE enum catalog (plus the existing finite numeric examples);
the underlying ordinary InputSource remains string since valid numeric
sources are not finite. A bounded native expected-context restoration uses
these trusted types for source literals and the actual instance's exact
control union for pair references. It uses the upstream autocomplete
context, not handcrafted type-completion approximations or authored
annotation insertion. No project code executes or runs through a second
general-purpose engine.

## Reproduce

With the previous pinned native build and actual generated LÖVE catalog
artifact including its host aliases:

```sh
D=internal/luau-migration-evidence/m1/deps
E=internal/luau-migration-evidence/m2/game-catalogs/input/repro
python3 scripts/luau-migration/domains/input/verify.py \
  --deps "$D" --native-libs "$D/build/luau" \
  --love-definitions internal/luau-migration-evidence/m2/project-model/host-candidate-3.d.luau \
  --evidence "$E" --jobs 2
```

The exact previous solver pin is unchanged. The harness records whether
the historical broad Joystick array return needed the isolated correction.
Actual upstream Frontend controls verify:

- scalar `get("confirm")` pack number, pair `get("move")` and
  `getRaw("move")` pack number/number, mixed typed name union pack
  number/number?, exact device literals, boolean press and pointer
  coordinate packs; all zero errors;
- actual native editor expected source alias includes keyboard,
  gamepad button and signed axis literals; pair context is the exact
  control union, and three actual signature variants are retained;
- computed and explicitly typed generic configs accepted with optional
  second return; lexical shadow unaffected;
- invalid source format/enum/numeric values, invalid pair count/references,
  name collision, wrong option/deadzone/input names and value types
  diagnosed; known singleton source passed through a variable is
  diagnosed as well, valid numeric source literals remain allowed;
- actual LÖVE Joystick array lookup accepted, wrong joystick/scalar
  option types rejected;
- retained Frontend uses imported `Baton.new` object, pair/one-number
  shapes exact, then edits only the provider so the former pair becomes a
  scalar and a control is removed. Importer sees the actual one-number
  pack, absent second value nil and original invalid name/assignment
  diagnostics.

Eleven authored Luau fixtures passed the shared adopted formatter and
`fmt --check`. This isolated qualification is not the complete public
CLI/LSP/API/MCP, runtime inspector, or real game performance gate; the
production generator/native adapter must provide the same actual types.
