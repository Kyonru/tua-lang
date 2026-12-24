---
icon: lucide/audio-waveform
---

# Cached audio analysis

Prepare reusable timing and waveform metadata with a built-in or external analyzer.

[← Audio overview](index.md)

## Cached Audio Analysis {#cached-audio-analysis}

### Built-In Analyzer {#built-in-analyzer}

Use the built-in content-addressed importer when Tua should decode the audio
and detect its beat automatically:

```toml
[[asset_pipelines]]
name = "audio"
builtin = "audio-analysis"
inputs = ["assets/audio/**/*.wav", "assets/audio/**/*.ogg", "assets/audio/**/*.mp3", "assets/audio/**/*.flac"]
output = "src/generated/audio"
version = "1"

[asset_pipelines.options]
envelope_hz = 20
tempo_min = 60
tempo_max = 200
confidence_warning = 0.35
```

Run `tua check`, `tua build`, or `tua watch`. Analysis happens before the game
is checked, and Tua materializes:

```text
src/generated/audio/catalog.tua
src/generated/audio/catalog_data.lua
src/generated/audio/audio-index.json
```

### Generated Files And Runtime Cost {#generated-files-and-runtime-cost}

The three files serve different consumers:

| File | Consumer | Purpose | Included in game build |
| --- | --- | --- | --- |
| `catalog.tua` | Tua compiler and game | Standard Luau typed facade. It gives catalog entries nullable lookup, completion and checking, then emits a Lua module that loads the runtime data. | Yes, as `catalog.lua` |
| `catalog_data.lua` | Game runtime | Immutable analysis records and numeric envelopes. Producer-generated LuaCATS comments expose the actual dictionary return contract to analysis without changing runtime values. `require("generated.audio.catalog")` loads this table. | Yes |
| `audio-index.json` | Diagnostics and VS Code Audio Workbench | Editor-friendly duplicate with paths, warnings, candidates, and preview data. Lua never imports it. | No |

Consequently, the JSON index does not affect Lua startup or runtime memory. It
is materialized under the source tree so editor tooling can refresh without a
live game connection, but Tua excludes it when building the game.

`catalog_data.lua` is currently eager: the first `require` parses and creates
the complete catalog table. At the default `envelope_hz = 20`, each analyzed
second contributes roughly 100 envelope values across broadband, low, mid,
high, and onset arrays, in addition to its beat grid. This is small for a few
tracks but can noticeably increase source size, startup parsing, and memory for
large sound libraries.

To keep the initial implementation predictable:

- restrict `inputs` to audio that actually needs analysis;
- lower `envelope_hz` when coarse gameplay energy is sufficient;
- use separate pipelines/catalogs for independently loaded game areas; or
- use a command analyzer that emits timing-only records when only `bpm`,
  `confidence`, and `beatOffset` are needed.

Lazy per-track envelope modules or a compact binary analysis pack would be a
valuable future optimization. They are not implied by the current facade: the
built-in `catalog_data.lua` remains intentionally plain, replaceable Lua.

Pass the generated catalog to `audioSystem` and set the scene's `analysis` to
the exact project-relative key stored in that catalog:

```tua
local analysis = require("generated.audio.catalog")

local audio = audioSystem({
  analysis = analysis,
  music = {
    sample = {
      analysis = "assets/audio/sample.wav",
      signature = { 4, 4 },
      layers = {
        track = { source = music("assets/audio/sample.wav") },
      },
    },
  },
})

audio:on("beat", function(event)
  print("beat", event.beat)
end)

audio:setMusicState("sample")
```

Authored `bpm` and `offset` take precedence. Without them, the scene uses the
detected `bpm` and `beatOffset` when `confidence` meets the system's
`analysisConfidence` threshold. Immediate playback does not require reliable
timing, but beat- and bar-quantized transitions do.

The `examples/love/audio-system` project demonstrates the complete flow with
`src/sample.wav`. Its catalog key is `src/sample.wav`, while LÖVE loads the
copied runtime asset as `sample.wav`.

The built-in importer uses bundled pure-Rust codecs and produces `catalog.tua`,
immutable `catalog_data.lua`, and `audio-index.json`. Results contain duration,
channel count, sample rate, RMS/peak, broadband and approximate low/mid/high
envelopes, onset strength, BPM, confidence, ranked tempo candidates, metrical
ambiguity, boundary influence, beat offset, and a beat grid. The pipeline's
content hash includes its options and audio bytes. Tua also includes the
bundled analyzer version, so analyzer upgrades invalidate stale catalogs
without requiring a manual pipeline `version` bump.

Decoding is streamed into envelope windows instead of retaining the complete
decoded waveform. The analyzer rejects tracks above 192 kHz, more than eight
channels, longer than one hour, decoded packets above 1,048,576 frames, or
analysis output above 1,000,000 envelope points. These fixed ceilings bound
memory and generated-catalog growth even when container metadata is missing or
incorrect.

Tempo analysis cannot always distinguish the musical quarter-note pulse from
half-time, double-time, or another strong subdivision. `tempoCandidates` keeps
up to five local correlation peaks and labels common relationships to the
selected tempo. `tempoAmbiguity` rises when a competing metrical candidate is
nearly as strong. `boundaryInfluence` reports how much the winning correlation
depends on the beginning or end of the file; edge-dominated candidates are
penalized before selection. Confidence incorporates all three signals and is
therefore confidence in the selected interpretation, not merely the presence
of a periodic pulse.

```tua
for _, candidate in ipairs(analysis["assets/audio/sample.wav"].tempoCandidates) do
  print(candidate.bpm, candidate.relativeScore, candidate.relation)
end
```

Authored scene timing remains authoritative when musical intent is known:

```tua
sample = {
  analysis = "assets/audio/sample.wav",
  bpm = 90,
  offset = 0.12,
  signature = { 4, 4 },
  layers = { track = { source = music("assets/audio/sample.wav") } },
}
```

### Command Analyzer {#command-analyzer}

Use `command` for a different decoder or beat tracker, proprietary metadata,
or an existing studio pipeline. A command pipeline does not invoke Tua's
built-in analyzer; the external program owns analysis and generated output.

```toml
[[asset_pipelines]]
name = "audio"
command = [
  "python3",
  "tools/analyze_audio.py",
  "--output", "{output}",
  "--manifest", "{manifest}",
  "{inputs}",
]
inputs = [
  "assets/audio/**/*.wav",
  "assets/audio/**/*.ogg",
  "tools/analyze_audio.py",
]
output = "src/generated/audio"
version = "my-analyzer-v1"
```

The command receives the substitutions and environment variables documented in
[Asset Pipelines](../../tooling/asset-pipelines/importer-reference.md#importer-environment). It must write every
generated file below `{output}` and a version-1 manifest at `{manifest}`. To
feed the result directly into `audioSystem`, emit a catalog with the built-in
runtime shape:

```tua title="generated/audio/catalog.tua"
export type AudioAnalysis = {
  path: string,
  bpm: number | nil,
  confidence: number,
  beatOffset: number,
  beatGrid: { number },
  energy: { number },
}

local catalog: { [string]: AudioAnalysis? } = require("./catalog_data")
return catalog
```

Generate a matching LuaCATS returned dictionary contract in the separate
`catalog_data.lua` file using the same schema as the facade; its comments
have no runtime cost. For small catalogs, a single standard Luau generated
module can instead declare and return its typed data table directly. The
nullable dictionary is intentional: a missing asset key is `nil`.

At minimum, automatic rhythm requires `bpm`, `confidence`, and `beatOffset` for
each project-relative asset key. `beatGrid` and energy arrays provide richer
gameplay and visualization data. Include the analyzer script in `inputs` and
bump `version` when hidden analyzer behavior changes so the cache invalidates.

`builtin` and `command` are mutually exclusive. Configure exactly one per
pipeline.

Detected timing is advisory. Author `bpm`, `offset`, and `signature` when a
transition must be musically exact. Low-confidence estimates produce a
diagnostic. Energy envelopes are intended for gameplay and visualization, not
sample-accurate DSP.

`requestAnalysis(path, options)` is an explicit fallback for dynamic files. It
decodes and scans on a LÖVE worker thread, delivers the result during `update`,
and caches it under LÖVE's save directory by file hash and analyzer version.
It is never started implicitly.
