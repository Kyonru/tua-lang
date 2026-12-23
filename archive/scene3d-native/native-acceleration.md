# Scene3D native acceleration experiment

**Status:** experimental, not a new Tua feature or a production backend.
Based on `0bde50fc181a1e96fc07a83df57c91ab914f7384`. This work
does not change public game APIs, the compiler, generated asset loaders, or
the default portable Lua runtime.

## What is being compared?

- **Lua:** existing Scene3D animation and mesh upload.
- **Packed Lua:** LuaJIT FFI arrays for source vertices and joint palettes, Lua
  deformation arithmetic, and a fresh LÖVE ByteData for packed mesh uploads.
- **Native:** the same packed inputs and outputs, with vertex deformation in a
  C++17 shared library called through a small C ABI and LuaJIT FFI.

Only skin deformation is delegated. Clip sampling, blending, hierarchy and
palette construction, scene submission, and shaders remain unchanged. The
benchmark injects the alternative deformer through a private animation loader
argument. Generated loaders continue to use the original four arguments.
Fresh geometry is retained per pose so that deferred draw submissions and
independent animation instances keep their existing behavior. Neither FFI nor
the native library is required by normal Tua game builds.

A separate headless experiment substitutes a native implementation of the
existing capsule-entry function in the actual Lua indexed collider space.
The broad phase, body updates, other shapes, and hit records stay in Lua.

## Reproduce

Use Python 3.11+, clang++, stock LÖVE 11.5 with LuaJIT and a GUI for the
skinning experiment. These runners have macOS/Linux shared-library build
paths; the desktop benchmark was exercised on macOS arm64. The separate
KNULLI port below runs on ARM Linux. Use a Tua binary built from
the experiment's compatible compiler revision, not a different migrating
language version. If needed, build it in this checkout with
`cargo build --release -p tua-cli` and use `target/release/tua`.

From the repository root of the experiment:

```sh
python3 scripts/scene3d_native/run.py \
  --tua target/release/tua \
  --actors 1,16,64 --warmup 45 --samples 60 --rounds 3

python3 scripts/scene3d_native/run_collision.py \
  --warmup 40 --samples 150 --rounds 4
```

Both runners find `love` and `clang++` on PATH (or the standard macOS
LÖVE application). Override with `--love /path/to/love` and
`--cxx /path/to/clang++` if needed. The skinning runner builds the real
Windward Run and animation example assets; `--skip-build` can reuse
compatible existing generated assets. For a quick smoke test, use
`--actors 1 --warmup 5 --samples 5 --rounds 1 --jit on` for skinning.

Each run compiles a local native library using optimization but without
fast-math or floating-point contraction. It stages an independent LÖVE
application under ignored `target/scene3d-native/`. The skinning harness
runs actual Scene3D instance updates, canvas drawing, mesh uploads, and
presentation in a 640×360 window. Timings, image evidence, environment and
source provenance, median/p95 statistics, and raw samples are generated in
that run's directory. Both JIT-enabled and JIT-disabled LÖVE are measured
separately. No library is installed or bundled in a game.

## Interactive performance lab

To feel the difference instead of running the timed benchmark:

```sh
python3 scripts/scene3d_native/play.py --tua target/release/tua
```

Use `--skip-build` after the compatible example assets have been generated,
`--detach` to leave an independently running local window, or `--smoke` to
exercise the controls and exit. The same animated Windward Run characters
keep playing when you change the private deformer; no scene restart,
asset reload or animation-clock reset is needed.

| Control | Action |
| --- | --- |
| 1 | Original Lua |
| 2 | Native C++ (initial selection) |
| 3 | Packed LuaJIT |
| Tab | Cycle implementations |
| Up / Down | Increase / decrease actors (1, 8, 16, 32, 64, 128) |
| J | Toggle JIT (initially enabled) |
| V | Toggle VSync (initially disabled) |
| O | Toggle camera orbit |
| R | Clear comparison readings |
| Esc | Exit |

The demo starts at 32 animated actors. The FPS counter and frame time
use real LÖVE loop intervals, not simulated time or GPU timestamps.
The update/draw timings are observed CPU wall times. The comparison
tiles retain the most recent live sample at matching actor count, JIT
and VSync settings. Allow a second or two after changing the backend for
the measurement to settle. These are interactive rolling averages and
not the controlled benchmark's trial medians.

## RG35XX Plus / KNULLI port

The interactive demo also has a 640×480 fullscreen layout and controller
inputs. It starts with eight actors, respects the handheld's JIT default
and requests VSync off.

```sh
python3 scripts/scene3d_native/build_handheld.py \
  --clang /opt/homebrew/opt/llvm/bin/clang++ \
  --linker "$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin/rust-lld" \
  --tua target/release/tua
```

Supply an LLVM clang++ supporting AArch64 ELF and either LLVM `ld.lld` or
Rust's bundled `rust-lld`; the paths above are examples for the tested Mac.
The same skinning kernel is compiled for Cortex-A53 with a freestanding
math/size wrapper, no target C++ sysroot, no imported system libraries and
no undefined dynamic symbols. The builder stages a `Scene3D Native Lab.sh`
launcher and a `tua-scene3d-native-lab/` directory under
`target/scene3d-native/knulli-*`. Use `--skip-build` to reuse compatible
generated Windward Run assets. The builder does not access the handheld.

Copy both the launcher and its companion directory into
`/userdata/roms/ports/` on KNULLI; the launcher uses the device's existing
PortMaster LÖVE 11.5 runtime and controller database. Refresh the game list
and open Scene3D Native Lab in Ports. The program writes its own
`port.log` in that port's directory. No firmware installation or replacement
of other ports is needed.

| Controller | Action |
| --- | --- |
| D-pad left/right or Start | Cycle backends |
| D-pad up/down | Actor count (1, 4, 8, 16, 32, 64) |
| L1 / R1 | JIT / VSync |
| Y | Toggle camera orbit (SDL gamepad mapping) |
| Select | Exit |

### Actual handheld run

December 11, 2026: deployed over USB ADB to the RG35XX Plus (KNULLI,
AArch64 Linux, Mali-G31 / OpenGL ES 3.2, PortMaster LÖVE 11.5,
LuaJIT 2.1.0-beta3). The controller was recognized as a mapped gamepad.
VSync was requested off and the resident runtime reported JIT off.
User-driven backend changes and actor-count changes were observed in
the port log. First rolling live samples with eight identical actors:

| Backend | Live FPS | Frame ms | CPU update ms |
| --- | ---: | ---: | ---: |
| Lua | 13.18 | 75.85 | 62.91 |
| Packed LuaJIT | 3.98 | 251.35 | 246.07 |
| Native C++ (after switching back) | 61.31 | 16.31 | 6.76 |

The initial native sample was 45.86 FPS; after switching to 16 and
32 actors, native samples were 48.99 and 30.25 FPS respectively.
The actual framebuffer screenshot and log are in the original local
run directory `target/scene3d-native/knulli-20261211-024912-645779/`.
These are live rolling samples during interaction, **not** controlled
trial medians or GPU timings. They demonstrate actual ARM Linux library
loading and practical gameplay responsiveness; a repeated handheld
benchmark remains separate work.

## Measured results — December 11, 2026

Apple M3 Max, macOS 26.6.1 arm64, stock LÖVE 11.5, LuaJIT
2.1.1700008891, OpenGL 4.1 (Metal driver). Actual generated Windward Run
Oopi model: 1,497 skinned vertices per actor. All three alternatives use
identical assets, animation time steps, and rendering. Three trials with
rotated backend order; 45 warmup and 60 measured frames per trial (180
samples per row). Fixed 60 Hz simulation timestep, vsync disabled.

### Animation update

All times are median / p95 milliseconds (lower is better).
Speedup compares median native update time with existing Lua **within the
same JIT mode**.

| JIT | Actors | Lua | Packed Lua | Native C++ | Native speedup |
| --- | ---: | ---: | ---: | ---: | ---: |
| on | 1 | 1.508 / 2.044 | 3.479 / 3.910 | 0.283 / 0.367 | 5.33× |
| on | 16 | 22.980 / 25.699 | 53.837 / 56.728 | 4.168 / 4.694 | 5.51× |
| on | 64 | 92.023 / 97.903 | 214.999 / 220.582 | 16.189 / 17.423 | 5.68× |
| off | 1 | 0.574 / 0.894 | 2.253 / 2.546 | 0.046 / 0.053 | 12.57× |
| off | 16 | 9.004 / 10.347 | 36.310 / 37.693 | 0.602 / 1.124 | 14.97× |
| off | 64 | 37.801 / 40.299 | 144.335 / 147.357 | 2.335 / 3.203 | 16.19× |

### Total update/draw/present loop

This is CPU-observed wall time through presentation of the benchmark
scene, **not displayed FPS, GPU-only timing, or a full game frame**.

| JIT | Actors | Lua | Packed Lua | Native C++ |
| --- | ---: | ---: | ---: | ---: |
| on | 1 | 2.022 / 4.029 | 4.100 / 5.250 | 0.607 / 3.045 |
| on | 16 | 25.221 / 28.069 | 55.038 / 58.089 | 5.307 / 8.441 |
| on | 64 | 98.741 / 105.353 | 217.195 / 223.522 | 18.242 / 20.850 |
| off | 1 | 0.930 / 3.818 | 2.673 / 4.874 | 0.315 / 2.201 |
| off | 16 | 11.366 / 14.396 | 37.202 / 39.290 | 1.043 / 4.303 |
| off | 64 | 43.345 / 47.557 | 145.904 / 149.056 | 3.894 / 6.207 |

Packed uploads make drawing cheaper even when the packed Lua arithmetic
is slower. At 64 actors with JIT on, the draw median drops from 5.751 ms
to 1.550 ms for packed Lua and 1.498 ms for native. The native backend
improves both deformation and upload. Packed Lua alone is not a win for
this workload.

JIT-enabled animation was unexpectedly slower than JIT-disabled animation
on this host. An optional, intrusive `trace_probe.lua` wrapper recorded
repeated trace aborts in existing and packed animation code. That is a
diagnostic lead, not an established cause; those instrumented timings are
not used here. Collider runs recorded nonzero compiled traces with JIT
enabled. Do not generalize the unusual skinning timings into a recommendation
to disable JIT. The machine was also running other development work; these
are repeated same-host comparisons, not isolated laboratory measurements.

### Capsule narrow phase

1,024 moving bodies, 256 short or long swept-sphere queries per tick.
Four alternating-order trials, 40 warmup and 150 measured ticks each
(600 samples per row). Times are milliseconds, median / p95 for the
whole query batch.

| JIT | Queries | Lua | Native C++ | Native speedup |
| --- | --- | ---: | ---: | ---: |
| on | Short | 0.319 / 0.414 | 0.252 / 0.394 | 1.27× |
| on | Long | 3.690 / 3.916 | 2.711 / 3.190 | 1.36× |
| off | Short | 0.488 / 0.641 | 0.423 / 0.556 | 1.15× |
| off | Long | 4.659 / 4.854 | 3.397 / 3.562 | 1.37× |

Native arithmetic helps, but the remaining Lua indexing, dispatch, and hit
handling limit the overall gain. The experiment does not justify rewriting
the entire collider world in C++.

## Correctness

- Both experimental skinning backends passed vertex/extent parity, pose
  independence and retention, seek/update/transition/pause/resume checks,
  native boundary checks, and actual rendered canvas parity.
- Oopi and a separate 24-vertex multi-influence animation fixture produced
  pixel-identical images with all three backends in both JIT modes.
  Maximum absolute geometry component differences were respectively
  5.635e-8 and 2.834e-8 (float output precision); extents matched.
- The existing Scene3D runtime fixture and generated animation checks passed
  on Lua 5.4 and the local LuaJIT runner using the unchanged default backend.
- The capsule experiment passed 2,006 geometry cases and 4,096 real indexed
  query comparisons in each JIT mode. All timed hit counts and checksums
  matched.
- Both C++ shared libraries compiled with warnings treated as errors. Lua
  formatting checks and Python syntax checks passed.

The full local evidence (ignored by Git) is in:

- `target/scene3d-native/20261211-021516-973412/` — `report.md`,
  `samples.csv`, `results.json`, process logs and PNG parity evidence.
- `target/scene3d-native/collision-20261211-022043-086932/` —
  `report.md`, `samples.csv`, `results.json` and process logs.
- `target/scene3d-native/trace-diagnostic/` — separate trace diagnostic.

The measured source files and asset hashes are available in those JSON
files, which record the experiment in its working tree before commit.
These paths describe the original local run; reproducing it creates new
timestamped directories.

## Recommendation and next decision

Keep Lua/Luau as the game-facing language and stock LÖVE as the host.
The largest demonstrated payoff is native CPU skinning, without changing
the Tua API or requiring an engine fork. A production decision should first
compare shader/GPU skinning and improve the Lua/JIT baseline. If a native
backend remains worthwhile, make it optional and keep the original portable
Lua implementation as the reference and fallback. Define a versioned ABI,
supported target matrix and packaging/loading policy, and run parity and
performance gates on the actual target devices. Never make ordinary game
builds depend on the presence of this experimental binary.

Controlled measurements qualify only the tested macOS workload. The live
KNULLI port demonstrates ARM Linux execution but does not establish broad
handheld performance or packaging support. Windows, other Linux devices,
mobile, web and console targets remain unqualified. GPU skinning, other Scene3D subsystems,
and whole-game performance have not been measured. Leave the collider
implementation in Lua unless realistic game profiles justify deeper
batching or a native broad phase.
