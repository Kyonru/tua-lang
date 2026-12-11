# M5 checked Signal TypePack contracts: isolated feasibility evidence

The M2 [Signal index](SIGNAL-INDEX.md) used exact static declarations and
acyclic `typeof` projections. That mechanism cannot represent a payload
established inside a function, a multi-result expression tail, a variadic
tail, or a type-only dependency opposite an authored require edge without
creating an artificial cycle. This experiment verifies an alternative using
only the retained upstream checker and trusted Signal domain relationships.
It does not change the production adapter or retire the existing projection.

## Mechanism

1. Reuse the session-owned Signal index's lexical bus identities, literal
   event names, source sites, and resolved edges. No ordinary expression or
   function type is inferred by the domain code.
2. Capture a payload **after an actual dirty upstream module check** using
   `FrontendOptions::customModuleCheck`. Require the checked call's
   `astOriginalCallTypes[call->func]` to contain the actual trusted emit
   MagicFunction identity. Read `astTypes` and `astTypePacks`, including
   first-value adjustment for non-final calls and final pack expansion.
   Clone the exact closed graph into an owned, frozen TypeArena. Reject
   pending/free/unresolved research shapes; do not stringify types for
   inference, comparison, or transport across arenas.
3. Compare complete payload packs using upstream mutual subtyping, with
   head arity and tail presence preserved. Use the already qualified
   early expected-arguments MagicFunction interface to provide a cloned
   upstream FunctionType for the callback, and actual native subtype
   verification. Expand a variadic tail to fixed callback parameters
   using upstream `extendTypePack`.
4. **Unannotated callback varargs:** the early solver hook alone is too
   late: the generator assigns `anyTypePack` before the hook runs.
   The pin's existing `Frontend::prepareModuleScope` and
   `Scope::privateTypePackBindings` can bind an exact concrete TypePack
   before constraint generation. After verifying the actual resolved
   listener marker, an analysis-only source projection inserts a private
   pack identifier at the authored ellipsis. The binding is the exact
   cloned remaining payload pack, including a finite heterogeneous pack;
   no authored cast, generic parameter, annotation, or text-rendered type
   approximation is required. The allocation belongs to the checking
   module's internal arena, not to a retained previous Module. Original
   source positions are mapped in both directions.
5. Keep one Frontend and use its ordinary dirty-module cache. Explicitly
   check only producers and requested entry, then invalidate subscribers
   whose actual contract changed. No artificial require edge, no project
   execution, and no second general-purpose type engine. The conservative
   event dependency graph includes same-module dependencies and ordinary
   imports. If an edited dependency could influence a cyclic event
   contract, clear the affected SCC (including prior cycle edges) before
   rechecking. A known seed may bootstrap an SCC internally; no provisional
   contract is published as qualified until every producer is captured and
   consistent. Unseeded cycles are explicitly unqualified, not a stale
   retained payload. Contradictory inferred producers retain the existing
   legacy unresolved-contract boundary.

This is a bounded feasibility worker (128 sources, 1 MiB, 256 active
events, 64 payload-head items, 4096 reachable graph nodes per capture, 8
convergence rounds). It preflights changed source with upstream AST and
rejects user-defined type functions; it never executes source. It excludes
explicit schema qualification and other Signal operations from this slice:
the existing M2 engine still owns them. Production integration needs shared
adapter cancellation, exact source-owner checks, stronger incremental graph
bounds, and the existing explicit precedence/runtime/tooling tests.

## Reproduce

Using the exact offline M1 pins and M2 static libraries:

```sh
python3 scripts/luau-migration/domains/signal_contract_spike_verify.py
```

The script compiles just the isolated harness, runs independent persistent
sessions, and records native results and source/archive SHA-256 hashes in
the ignored `internal/luau-migration-evidence/m5/signal-contract-spike/`
directory. It does not change the pinned sources or production libraries.

Evidence on arm64 macOS:
- Luau `54a2ea00831df4c791e6cfc896a98da75d1ae126`, Luau LSP JSON
  `cfa5c378c6370f0eca852910e6fbdf8e4d8921c6`.
- Executable SHA-256 `a36d931750a95bf6d5b76ab3883deb648ea908723bfe903b4ca43215b3639fe8`.
- Linked Analysis archive SHA-256 `d6a32c89e87cc1a6f7684d482a2760230c99bc601b7758eab3bfed3eee5c8aad`.
- Result report SHA-256 `3229db405024f3b743cbffd7d2ff9de269473e7325f0119ac56d8aec0b3506e4`.
- **10 persistent fixture groups passed.** These inspect actual returned
  upstream types, field completions and diagnostic spans.

| Scenario | Cold module checks | Warm | Verified result |
| --- | ---: | ---: | --- |
| Nested cross-module emitter | 3 | 0 | Record members and numeric amount in callback; actual field completion |
| Reverse authored dependency | 5 | 0 | Exact same types; bad producer overlay rechecks only producer/listener, original diagnostic; restore precision |
| Non-final and final multi-result calls | 2 | 0 | First call adjusted to one value; tail expands |
| Variadic producer, fixed receiver | 2 | 0 | Both fixed parameters number |
| Variadic producer, vararg receiver | 2 | 0 | Tag string, received vararg number |
| Finite mixed pack to vararg receiver | 2 | 0 | Record, number, string from authored ellipsis |
| Mixed fixed and vararg receiver | 2 | 0 | Fixed record and remaining number/string |
| UTF-8 same-line projection | 2 | 0 | Exact original byte-range type error after generated annotation |
| Seeded event SCC | 3 | 0 | Number propagation, seed deletion unqualified/no provisional results, string seed restoration, number restoration |
| Consistent/contradictory producers | 2 | — | Concrete agreement, no arbitrary choice on contradiction, restore precision |

The reverse-dependency isolated ordinary edit scans the changed domain
index entry but checks zero ordinary modules in the requested closure.
This evidence is correctness/ownership/convergence evidence, not a claim
that every Signal feature or interactive latency target is now qualified.
