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
