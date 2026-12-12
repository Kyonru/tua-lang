# M1-EXT-08 matched analyzer experiment

This is a feasibility measurement, not a production analyzer or a replacement
for the frozen M0 workload. It runs deterministic, inert repository fixtures
only, never user projects, game Lua, or user-defined type functions. The
candidate and control use the M1 pins in `../analyzer/pins.json` and Luau's
constraint solver, each in a fresh Python process with one persistent native
session per fixture. There is no second general-purpose checker in either path.

## Reproduce

Use the matching candidate and upstream archives/build outputs from the M1
analyzer experiment; stop concurrent compilers and other heavy work before
collecting timing evidence.

```sh
evidence=internal/luau-migration-evidence/m1
python3 scripts/luau-migration/performance/build.py \
  --deps "$evidence/deps" --out "$evidence/performance/control"
python3 scripts/luau-migration/performance/run.py \
  --candidate "$evidence/deps/adapter-build/libtua_luau_spike.dylib" \
  --upstream "$evidence/performance/control/libtua_perf_upstream.dylib" \
  --out "$evidence/performance/matched"
```

On Linux use the corresponding `.so` libraries. If the adapter was rebuilt
elsewhere, use that exact binary path. The build metadata pins archive, input
source, projection, linked libraries and output digests; do not compare reports
from unrelated source or dependency revisions. The harness also records fixture,
overlay, library and harness hashes, host and settings.

Default sampling: five fresh session cold checks; twenty unchanged queries;
twenty cycles each of unreachable source edit, local comment edit, imported
type-changing edit, repeated changed snapshot, restore and stale request;
ordinary module identity churn with restoration; incomplete source/recovery;
pre-cancellation; five timer-driven cold check cancellations and recoveries;
twenty serial contention rounds of 32 background queries with a foreground
arrival at 10 ms. A foreground request is serviced between background requests,
not concurrently with mutation of a native session. Report rounds where the
background queue drained before this arrival separately. The native solver has
the M1 two-second per-module time limit; each child has a separate process
deadline. The source cap is 128 modules and the request cap is 1 MiB.

Fixtures:

- Ordinary host declarations, operator and generic inference, mixed extension
  imports, lexical shadowing and multi-return calls (four sources, including one
  unreachable).
- ECS heterogeneous callbacks with order-sensitive component types, nested
  cross-module aliases, and an imported component schema edit (four sources).
- Signals heterogeneous callback tuples derived from cross-module emit sites,
  with an emitter overlay changing the callback type (five sources).
- Ordinary plus 96 independent direct dependencies (100 sources, 99 reachable).
  This illustrates dependency-closure invalidation, not the frozen representative
  M0 project.

Every sample is checked against expected real checker types/diagnostics, and
unchanged queries must reuse bindings, report zero validated/dirty/checked
modules and perform no frontend rebuild or domain projection. The import
overlay changes the checked type and diagnostics, then restoration checks the
same authored binding and query result. Ordinary reachable module identity churn
drops the old graph, testing the prototype's bounded eviction policy. Timer
cancellation records whether cancellation was actually delivered or the request
finished before the timer. Cancellation and stale responses cannot publish
queries, and subsequent checks must recover.

## Interpret the report

Each fixture's `*-candidate.json` and `*-upstream.json` contain raw samples,
including CPU/wall milliseconds, response size, status, diagnostics count,
cancellation delivery, and native metrics. `summary.json` aggregates median
and nearest-rank p95 and reports candidate/control p95 deltas and ratios. The
candidate measures the native analysis boundary, including JSON decode/encode,
target preflight, cached/updated domain extraction, upstream analyze and
autocomplete, value/type/import facts and authored mapping. The control uses
the same pinned native frontend and ordinary fixture, and for domain fixtures
materializes **exactly** the same trusted analysis-only projection before
starting its native analysis timer. The last projected control snapshot is
cached; preparation time (when not cached) is reported separately as excluded
from the baseline. The control does not map projected spans back or extract
the candidate's extra usage/import facts. Thus the comparison estimates total
adapter overhead over a minimal upstream semantic equivalent, not the isolated
cost of a single inference rule or full editor round trip. Ordinary cold
"validation" metrics differ since the candidate counts definition inputs too.

The memory metric is the process peak resident set (Python and libraries
included), not the live size of the retained Luau arenas. It is paired with
exact counts of reachable retained modules, validated inputs, dirty IDs and
actual solver checks; high-water memory cannot by itself prove absence of a
leak. Gross 100-module smoke checks apply the 250 ms warm p95, 1500 ms
all-request completion p95, and 1024 MiB peak RSS ceilings, but meeting those
ceilings does not qualify the original M0 regression budgets. Contention
completion includes harness preparation and scheduling, unlike the native call
latency. This is neither protocol timing, nor visible VS Code suggestion/hover
latency, nor an installed editor memory measurement.

For a longer alternating overlay soak on a specific fixture:

```sh
python3 scripts/luau-migration/performance/run.py \
  --candidate "$evidence/deps/adapter-build/libtua_luau_spike.dylib" \
  --upstream "$evidence/performance/control/libtua_perf_upstream.dylib" \
  --out "$evidence/performance/ordinary100-soak" \
  --fixture ordinary100 --soak-seconds 600 --soak-interval 5
```

This adds at least ten minutes **per engine**, with the same interval and
alternating authored snapshots, checking the type and diagnostics on each edit
and repeating that snapshot to verify cache reuse. The raw soak records elapsed
time, peak RSS and retained module counts each cycle. For domain extraction
soak use `--fixture ecs` or `--fixture signals` and a separate output folder.
A long native soak is still not a representative editor workload. The final
M8 editor, baseline regression, protocol and visible widget gates remain.

In the original measured adapter, the experimental ECS/Signals projection
is bounded and reused unchanged, but any changed source recomputes that
fixture's domain projection. The
`projectionRecomputes` metric intentionally exposes this; zero solver checks
on an unreachable edit does not mean zero domain scan work. Production needs
incremental domain facts keyed by resolved binding and source/dependency
revision rather than whole-domain scanning after an unrelated edit.

## Matched retained-session results

The original retained-session adapter (native library SHA-256
`7bb9a7751b6182c020a011254fff9f8d19a08c8f81da970b21e3b14564a4b63d`)
was compared with a freshly linked unmodified upstream control
(`526c32860915c91ec1ccd75b5d920bc538498899e2586cae66e8594fab0fe500`).
The matched run used the default sample counts, no concurrent compiler,
and completed 6,640 validated samples across eight runs. Report:
`m1/performance/matched-final/summary.json` under the ignored evidence root,
SHA-256 `2d4fc11a89673bdaf17a6312bb64b0fa1798a8174815152a20cb0a2bff66faca`.

Native boundary p95 in milliseconds (control → adapter):

| Fixture | Cold | Warm | Local edit | Dependency edit | Adapter peak RSS (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| ordinary | 5.638 → 3.801 | .061 → .156 | .385 → .542 | .427 → .567 | 37.17 |
| ECS | 4.934 → 5.356 | .229 → .635 | 1.260 → 1.641 | 4.588 → 4.912 | 38.25 |
| Signals | 3.775 → 4.283 | .183 → .263 | .651 → 1.015 | 3.665 → 3.849 | 37.34 |
| ordinary100 | 7.555 → 7.778 | .282 → .548 | 2.672 → 2.875 | 2.427 → 2.709 | 64.88 |

All five timer-driven cancellations per run were delivered and returned
cancelled; recovery and stale rejection passed. Unchanged queries did zero
validation, dirtying, solver checks, rebuilds, and projection work. The
ordinary100 unreachable edit validated one source and checked zero; local
edit checked one and imported-type edit checked two, with 99 modules retained
through identity churn. Domain dependency changes rebuilt definitions and
the frontend on every tested cycle. The adapter warm overhead is real even
though absolute p95 is below 1 ms on these small fixtures. These figures are
not the required matched frozen Tua comparison, 1000-module protocol suite
or visible editor latency.

The subsequent domain-connected cache experiment (see analyzer README)
excludes disconnected ordinary source subtrees and verifies that an ordinary
edit no longer recomputes the domain projection. The above measured results
are intentionally preserved for the original adapter; they do not claim
performance numbers for the refined implementation.

## Production matched real-game and visible-editor gates

The M0 experiment's real-game protocol harness is retained as
`real_games.js`. It keeps its original three source anchors, five fresh
completion and hover servers each, one warmup and twenty repeated
completion and hover requests, twenty distinct diagnostic overlay versions,
and one warmup plus five timed CLI check, uncached build and cached build
processes. The candidate uses the actual upstream type diagnostic code
`TL1100` at the authored invalid binding; the legacy reference uses
`TL1003`. No file is modified by an editor request. Assets and build
artifacts are prepared in a disposable project copy.

Run on the **same quiet macOS host** as the frozen baseline, with no
concurrent builds, native tests or graphical replays. The argument
`--conditions quiet` is the caller's scheduling attestation; use
`discovery` for nonquiet troubleshooting. It does not measure UI paint.
The report contains raw samples, source and binary digests, fixture
manifests, sampled RSS and failure records. Comparison reports the
unchanged M0 budget (+5% warm p95 and representative CLI median), cold
and CLI p95 separately, and RSS. A budget review returns exit code 2;
a workload failure returns exit code 1. Never interpret an incomplete
sample set or a discovery run as a passed acceptance gate.

```sh
evidence=internal/luau-migration-evidence
mkdir -p "$evidence/m7"
node --test scripts/luau-migration/performance/real_games.test.js
node scripts/luau-migration/performance/real_games.js \
  --tua target/release/tua --projects examples --language luau \
  --revision "$(git rev-parse HEAD)" --conditions quiet \
  --baseline "$evidence/m0/projects/real-game-profile-quiet.json" \
  --out "$evidence/m7/real-games-final"
```

For a matched frozen binary repeat, use `--language legacy`,
`--tua "$evidence/m0/tua-baseline"`, the M0 project tree under
`$evidence/m0/projects/tree/examples`, its recorded revision, and a **new**
output directory. Do not overwrite the M0 raw evidence.

`visible_editor.js` measures **real VS Code command-trigger-to-visible
DOM widget latency**, using the actual staged extension and packaged bin/tua,
not an LSP simulation or a mock server. It uses the M0 Windward Run actual
member completion/hover positions, one warmup and twenty samples per
operation, the same explicit command, 75ms delay between attempts, 10ms
DOM poll interval, and verifies an actual expected completion label and
hover token in the visible widget. Before each measured sequence it
verifies the real provider against the newly edited/restored source;
that transition readiness is recorded separately from widget latency,
so a stale pre-transition provider response or cold restore is not
misreported as a warm widget failure. It saves actual screenshots separately.
This includes extension-host and renderer scheduling; it is **not** physical
keyboard/pointer-to-paint latency. Tua's automatic/model suggestions are
disabled for the matched workflow. Use an installed VS Code executable
(`VSCODE_EXECUTABLE_PATH` may select it); the runner does not download a
different editor, access an existing user profile, or make model requests.
The matching macOS launcher uses the existing editor replay's sandbox
policy: outbound networking is denied except loopback CDP, including
built-in editor services. Both final comparison hosts use this same policy.

M0's original UI measurement was provisional, so repeat it in a quiet
window before comparing the candidate. Both runs must use the same editor
version and matching settings, source anchors and sample counts. The
staged extension path can be the local VSIX's extracted `extension/`
directory or the frozen release staging directory with its packaged
compiler and compiled JS entrypoint. This command is a local test only;
installation/package smoke and actual UI timings are distinct gates.

```sh
node scripts/luau-migration/performance/visible_editor.js \
  --extension "$evidence/m0/extension-stage/editors/vscode" \
  --projects "$evidence/m0/projects/tree/examples" \
  --revision 5938117f43834a2d7b745471a11bf7281868ee33 \
  --conditions quiet --out "$evidence/m7/visible-legacy"
node scripts/luau-migration/performance/visible_editor.js \
  --extension /path/to/candidate/staged/extension \
  --projects examples --revision "$(git rev-parse HEAD)" \
  --conditions quiet --baseline "$evidence/m7/visible-legacy/report.json" \
  --out "$evidence/m7/visible-adopted"
```

The `--project` flag selects either other real-game fixture for additional
visible-editor coverage; M0's measured UI comparison is specifically Windward
Run. Keep all output directories distinct and all failures/timeouts in the
ledger. Protocol-only performance is never a substitute for these checks.

## Representative production profile and long-session retention

The shared representative generator now selects actual adopted Luau by
default. A frozen legacy comparison must explicitly set
`TUA_REPRESENTATIVE_LANGUAGE=legacy` (baseline compatibility mode does
this automatically). Ordinary project-100 source bytes are identical.
The original 1000-module main used 999 simultaneously active local
require bindings; Luau's compiler rejects that past the 200-local
limit, as does stock Lua. The adopted generator preserves all 999
bindings and literal require edges, partitioned into seven ordinary
lexical scopes (14 extra delimiter lines). Single-file volume fixtures
likewise scope filler locals while preserving their 1000/5000-line
budgets. Cyclic declaration fixtures use standard .d.luau module
imports/aliases; cyclic graphs remain analysis workloads, not a promise
that cyclic runtime require calls can execute successfully.

The existing profile keeps cold/warm/contended workloads, checks a real
native typed completion, and obtains readiness from actual retained
native check metrics instead of waking a second legacy project engine.
It preserves inline and diagnostic gates; an unavailable native operation
fails rather than being silently skipped. Its full-document range ends
at actual EOF (equivalent to the legacy clamped range). Use the M0
matched sampling and the unchanged absolute ceilings; the final
comparison also checks the +5% warm p95 target.

```sh
evidence=internal/luau-migration-evidence
TUA_REPRESENTATIVE_LANGUAGE=luau \
TUA_REPRESENTATIVE_FIXTURES=project-100,project-1000 \
TUA_REPRESENTATIVE_COLD_REPEAT=5 TUA_REPRESENTATIVE_WARM_REPEAT=20 \
TUA_REPRESENTATIVE_CONTENTION_REPEAT=20 TUA_REPRESENTATIVE_BACKGROUND_BURST=32 \
TUA_REPRESENTATIVE_CONTENTION_DELAY_MS=10 TUA_LSP_REQUEST_TIMEOUT_MS=60000 \
TUA_REPRESENTATIVE_WARM_TIMEOUT_MS=120000 \
TUA_REPRESENTATIVE_COMPLETION_P95_BUDGET_MS=1500 \
TUA_REPRESENTATIVE_WARM_COMPLETION_P95_BUDGET_MS=250 \
TUA_REPRESENTATIVE_MEMORY_BUDGET_MIB=4096 \
TUA_REPRESENTATIVE_FIXTURE_ROOT="$evidence/m7/representative-fixtures" \
TUA_REPRESENTATIVE_PROFILE_OUT="$evidence/m7/representative-final.json" \
node editors/vscode/scripts/lsp-representative-profile.js target/release/tua
python3 scripts/luau-migration/performance/compare_representative.py \
  --baseline "$evidence/m0/representative-quiet.json" \
  --candidate "$evidence/m7/representative-final.json" \
  --output "$evidence/m7/representative-comparison.json"
```

The final comparison enforces the stricter 1024 MiB ceiling on the
100-module workload independently from the 4 GiB 1000-module ceiling.

A separate `retained_editor_soak.js` keeps a **production LSP**
server alive for at least 600 seconds and 114 edit cycles. It alternates
actual cross-module Signal payload types, verifies the upstream contextual
callback hover and exact typed completion after each unsaved overlay,
waits for a unique fresh diagnostic location, checks that repeated
varied requests reuse the exact retained input/Frontend, and actually
opens/queries/closes new unsaved module identities every tenth cycle.
It records checked/validated/retained module counts and samples process
RSS. Static retained count must return to the initial count after churn;
the RSS ceiling is 1024 MiB, last-12 vs first-12 median growth must not
exceed max(32 MiB, 10% of the initial median). RSS is an external
allocator/high-water observation, not mathematical proof of no leak.
Use `--conditions resource-only` if quiet scheduling is unavailable;
the result then cannot be used to claim latency thresholds.

```sh
node scripts/luau-migration/performance/retained_editor_soak.js \
  --tua target/release/tua --conditions quiet \
  --out "$evidence/m7/retained-editor-final"
```

A short `--discovery-seconds` run exercises the fixture without claiming
the ten-minute gate. Actual RSS requires host permission for `ps`; a
missing sample fails explicitly rather than becoming a zero-memory pass.

### Exact native editor response reuse

The coordinator retains at most 32 already-published, complete ordinary
native completion lists within a 1 MiB approximate payload/allocation budget
(plus one immutable settings policy). The key includes the current project
revision, open-document generation and version, full request parameters,
workspace settings and client presentation capabilities. It is invalidated
on source/dependency/config revisions. Incomplete or ranking-limited lists,
domain-specialized lists, errors, cancelled requests and stale responses
are not stored. This is an LSP presentation cache, not another analyzer;
`tua/cacheStats.nativeCompletionCache` reports its actual hits, misses,
entries and approximate bytes separately from completed native Frontend
health. A separate, equivalently bounded `nativeDefinitionCache` accepts
only the ordinary native definition producer's nonempty, non-omitted
authored locations. Source-specialized Signal, asset, shader and builtin
schema navigation, nulls and partially resolved requests are never stored. Representative warm-up explicitly proves a genuinely retained
upstream hover check even when completion presentation is memoized.

The equally bounded `nativeInlayCache` retains checked inlay responses for
the exact requested range. The producer requires clean native diagnostics,
resolved imports, and qualified domain facts. Editing a dependency
invalidates the complete response even when the requesting file and range
are unchanged.

Run the real stdio LSP memo verification with the production binary:

```sh
node scripts/luau-migration/performance/verify_completion_memo.js \
  --tua target/release/tua \
  --out internal/luau-migration-evidence/m7/completion-memo
```

This checks identical repeated results, forty genuinely distinct cursor
misses, capacity eviction, changed dependency types and members, an
authored overlay, distinct trigger context, and exact authored definition
locations before and after a dependency's declaration moves. It also measures
twenty inlay hits, verifies that a different range misses, and checks a fresh
imported type after a dependency edit. The matched quiet M0 comparisons use
their own workload and record separate results from these protocol samples.
