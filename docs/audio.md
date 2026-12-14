---
icon: lucide/audio-lines
---

# Audio Systems

`audioSystem({...})` is Tua's compiler-aware audio layer for LÖVE. It manages
polyphonic cues, hierarchical control buses, priorities, fades, music scenes,
rhythm events, effects, positional sources, and development snapshots while
leaving `sound(...)`, `music(...)`, and raw `love.audio` available.

## Play One Sound

Put a WAV file at `src/assets/jump.wav` in a default project, then use this as
`src/main.tua`. Press Space to play it. No analysis pipeline is needed:

```tua
local audio = audioSystem({
  cues = {
    jump = { source = sound("assets/jump.wav") },
  },
})

function love.update(dt: number)
  audio:update(dt)
end

function love.keypressed(key: string)
  if key == "space" then
    audio:play("jump")
  end
end
```

For a project with included sound fixtures, open
[the audio-system example](examples.md#examplesaudio-system).

For spoken lines, keep subtitles in localization catalogs and recordings in
audio cues. The [localized voice recipe](localization.md#spoken-audio-and-subtitles)
shows explicit language selection and fallback; `audioSystem` does not change
its cue source automatically when `I18n.setLocale` changes.

## Add Buses And Music

The larger configuration below also needs the named music assets and the
`generated.audio.catalog` module produced by the
[audio-analysis pipeline](#cached-audio-analysis). The analysis catalog is
optional: omit the `analysis` fields when you do not use generated metadata.

```tua
local audio = audioSystem({
  maxVoices = 64,
  buses = {
    master = { volume = 1 },
    music = { parent = "master", maxVoices = 8 },
    sfx = { parent = "master", maxVoices = 32 },
  },
  cues = {
    jump = {
      source = sound("assets/jump.wav"),
      bus = "sfx",
      priority = 40,
      maxVoices = 4,
      overflow = "steal",
      fadeIn = 0.02,
    },
  },
  music = {
    exploration = {
      analysis = "assets/exploration.ogg",
      signature = { 4, 4 },
      layers = {
        base = { source = music("assets/exploration.ogg") },
        drums = { source = music("assets/exploration-drums.ogg"), volume = 0 },
      },
    },
  },
  analysis = require("generated.audio.catalog"),
})

function love.update(dt: number)
  audio:update(dt)
end
```

Tua derives exact cue, bus, scene, and layer names from a static declaration.
Misspelled names are type errors and editor completion only proposes configured
names. A local runtime binding named `audioSystem` takes precedence over the
built-in, following the same replacement rule as other Tua helpers.
Static configuration errors such as unknown parent buses, bus cycles, and
invalid voice limits report `TL5009` at the offending option.

## Voices, Limits, And Fades

`play` returns an `AudioVoice | nil` and `"started"`, `"stolen"`, or
`"rejected"`. Limits apply globally and at bus and cue level. When a constrained
group is full, `steal` selects its lowest-priority, oldest voice. Voices started
in the same update are ordered by their play calls, including reused voices.
An incoming
voice cannot steal a higher-priority voice. `overflow = "reject"` can be set at
system, bus, or cue level; the nearest setting wins.

Voice, cue, bus, and ancestor-bus gains multiply. Fades accept seconds or
`{ duration = 0.25, curve = "smoothstep" }`; available curves are `linear`,
`smoothstep`, and `exponential`. Voice handles are generation checked, so a
handle cannot mutate a pooled record after that record has been reused.

Use `pauseBus`, `resumeBus`, `stopBus`, `setBusVolume`, and `setBusMuted` for
groups. `snapshot()` returns detached counts, effective bus gains, fades,
music state, analysis state, and started/stolen/rejected counters. `subscribe`
observes active-voice and music-state changes; an update with unchanged control
state does not notify it. Typed `on` and `once` cover voice lifecycle, bus
changes, fades, music transitions, beats, bars, effects, and analysis.

The snapshot keeps music information under `music`, while the smaller
`subscribe` state has a top-level `musicState` field:

```tua
local snapshot = audio:snapshot()
local current: string | nil = snapshot.music.state
local pending: string | nil = snapshot.music.pending
local drift: number = snapshot.music.layerDrift
local sfx = snapshot.buses["sfx"]
if sfx then
  local sfxGain: number = sfx.gain
end
```

Snapshot bus entries also expose `volume`, `muted`, `activeVoices`, and
`fading`; `analysis[path]` contains the analysis status string. The top-level
`AudioSnapshot` has a fixed field set: a misspelled field such as
`snapshot.musicState` reports the upstream type diagnostic `TL1100`.
Use `snapshot.music.state` for the current music state. Nested music and bus
records remain ordinary open record types, and bus entries are nullable
dictionary values.

## Music Scenes

Scenes contain synchronized layers. `setMusicState` accepts an immediate,
beat, or bar transition and an optional fade. With a scene named `combat` and
a layer named `drums` configured:

```tua
audio:setMusicState("combat", { quantize = "bar", fade = 0.5 })
audio:setMusicLayer("drums", 1, { duration = 1, curve = "smoothstep" })
```

The leading Source's `tell("seconds")` value is the music clock. The runtime
emits every skipped beat and bar after a long frame and seeks other layers only
when their drift exceeds `driftTolerance` (0.03 seconds by default). Different
tempo scenes leave on the current grid and start on the destination's grid;
Tua does not pitch-shift or time-stretch music.

A quantized transition returns
`"analysis-pending"` if neither authored nor sufficiently analyzed timing is
available. Detected timing must meet `analysisConfidence` (0.35 by default).
Use `loopRegion = { start = 8, finish = 40 }` for a sample-position loop.

## Effects And Positioning

Named effects call `love.audio.setEffect` and are namespaced per audio-system
instance. LÖVE does not expose DSP mixer buses, so bus effects are inherited
and applied to each Source; this is control-bus behavior rather than a native
mixer graph. Unsupported effects emit `effectUnsupported` and other playback
continues.

Pass `position`, `velocity`, `direction`, `attenuation`, `cone`, or `relative`
to `play`. LÖVE positional playback only works for mono sources. The built-in
analyzer reports stereo files so this mistake is visible before runtime.

A voice uses the effect named in `play`'s `effect` option, then the cue's
`effect`, then the nearest bus up the parent chain that sets one.

## Audio API

### System

| Method | Behavior |
| --- | --- |
| `update(dt)` | Advance fades, the music clock, beat and bar events, and finished analysis jobs. Call it once per frame. |
| `play(cue, options?)` | Start a voice. Returns `voice, "started"`, `voice, "stolen"`, or `nil, "rejected"`. |
| `pauseBus(bus, fade?)` | Pause every active voice on `bus` and its child buses. Returns `false` for an unknown bus. |
| `resumeBus(bus, fade?)` | Resume the paused voices on `bus` and its child buses. |
| `stopBus(bus, fade?)` | Stop every active voice on `bus` and its child buses and return how many were stopped. |
| `setBusVolume(bus, volume, fade?)` | Set a bus volume from 0 to 1, optionally fading. |
| `setBusMuted(bus, muted)` | Mute or unmute a bus without changing its volume. |
| `setMusicState(scene, transition?)` | Switch music scenes. Returns `"started"`, `"scheduled"` (waiting for the next beat or bar), `"analysis-pending"`, or `"unknown-state"`. |
| `setMusicLayer(layer, volume, fade?)` | Fade one layer of the current scene. Returns `false` when no such layer is playing. |
| `setListenerPosition(x, y, z)` | Move the listener for positional audio. |
| `setListenerVelocity(x, y, z)` | Set the listener's velocity, for Doppler effects. |
| `setListenerOrientation(fx, fy, fz, ux, uy, uz)` | Set the listener's forward and up vectors. |
| `on(event, listener)`, `once(event, listener)` | Listen for an [audio event](#events) and return a function that removes the listener. |
| `off(remove)` | Call a removal function returned by `on` or `once`. |
| `subscribe(listener)` | Run `listener(state, previous)` when the active-voice count or music state changes, where `state` is `{ activeVoices, musicState }`. Returns an unsubscribe function. |
| `snapshot()` | Return a detached table of voice counts, effective bus gains, fades, music state, analysis status, and started, stolen, and rejected totals, for debugging overlays. |
| `requestAnalysis(path, options?)` | Analyze a file at runtime; see [Cached Audio Analysis](#cached-audio-analysis). |

Every `fade` argument accepts seconds or
`{ duration = 0.25, curve = "smoothstep" }`.

### Play Options

`play`'s options override the cue's settings for one voice:

| Option | Meaning |
| --- | --- |
| `volume` | Voice volume from 0 to 1, multiplied by the cue and bus gains. |
| `pitch` | Playback rate; `1` is normal. |
| `priority` | Used when a limit forces a voice to be stolen. |
| `looping` | Loop the source. |
| `fadeIn` | Fade in from silence. |
| `effect` | Name of a configured effect. |
| `position`, `velocity`, `direction` | `{ x, y, z }` or `{ x = ..., y = ..., z = ... }` for positional sources. |
| `relative` | Position the source relative to the listener. |
| `attenuation` | `{ reference, maximum }` distances. |
| `cone` | `{ innerAngle, outerAngle, outerVolume }`. |

### Voices

`play` returns a voice handle. Once the voice ends or is stopped, stolen, or
released by `stopBus`, its handle goes stale: every method returns `false` and
`status()` returns `"released"`. Voices are pooled, so this guarantees an old
handle can never control a newer sound that reused its record.

| Method | Behavior |
| --- | --- |
| `pause(fade?)` | Fade out, then pause. |
| `resume(fade?)` | Resume from silence, fading back to the voice volume. |
| `stop(fade?)` | Fade out, then stop and release the voice. |
| `fadeTo(volume, fade?)` | Change the voice volume over time. |
| `setVolume(volume)` | Change the voice volume immediately, cancelling any fade. |
| `setPitch(pitch)` | Change the playback rate. |
| `setPosition(x, y, z)` | Move a positional voice. |
| `isPlaying()` | Return `true` while the source is playing. |
| `status()` | Return `"playing"`, `"paused"`, `"stopping"`, `"ended"`, or `"released"`. |

```tua
local engine = audio:play("engine", { looping = true, volume = 0 })
if engine then
  engine:fadeTo(0.8, 0.5)
end

function stopEngine()
  if engine then
    engine:stop(0.25)
  end
end
```

### Events

`on` and `once` are typed for these events and their payload tables:

| Event | Payload |
| --- | --- |
| `voiceStarted` | `cue`, `voice`, `result` (`"started"` or `"stolen"`), `priority` |
| `voiceStolen` | `cue`, `stolenCue`, `priority`, `stolenPriority` |
| `voiceRejected` | `cue`, `reason` (`"unknown-cue"` or `"voice-limit"`), and `priority` for a voice-limit rejection |
| `voiceEnded` | `cue`, `voice`, `reason` (`"ended"`, `"stopped"`, `"bus-stopped"`, or `"stolen"`) |
| `fadeComplete` | `bus` for a bus fade, or `cue` and `voice` for a voice fade |
| `busChanged` | `bus`, `volume`, `muted` |
| `musicTransitionScheduled` | `state`, `quantize` |
| `musicTransitionStarted`, `musicTransitionCompleted` | `state` |
| `beat` | `state`, `beat`, `position` (seconds) |
| `bar` | `state`, `bar`, `position` (seconds) |
| `effectUnsupported` | `effect`, `reason` (`"platform"` or `"rejected"`) |
| `analysisReady` | `path`, `analysis`, and `cached = true` when read from the cache |
| `analysisFailed` | `path`, `reason` |

```tua
-- Pulse the HUD on every bar of the current music scene.
local stopPulse = audio:on("bar", function(event)
  hud.pulse = 1
end)

-- Later, when the HUD is removed:
audio:off(stopPulse)
```

## Cached Audio Analysis

### Built-In Analyzer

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

### Generated Files And Runtime Cost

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

The `examples/audio-system` project demonstrates the complete flow with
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

### Command Analyzer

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
[Asset Pipelines](asset-pipelines.md#importer-environment). It must write every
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

## Audio Workbench

Open **Tua: Show Audio Workbench** to inspect cues and music scenes while you
edit. The cue view shows the source kind, resolved asset when
static, bus, effect, gain, pitch, voice limit, overflow, and fade. The scene
view shows authored tempo, signature, loop region, and its own layers. Each
source item opens at its declaration.

When generated analysis matches a cue
asset, the view shows its duration, channels, sample rate, peak, and bounded
energy envelope. That plot is analysis data, not a waveform or live meter.

Tempo analysis appears separately with its confidence; it does not replace
authored BPM. Computed values are labeled as such, and this static view does
not invent a live playhead or voice meter.

**Play cue** builds a disposable Tua project and auditions the selected static
asset through `audioSystem:play` in an isolated LÖVE process. **Play scene**
auditions static streamed layers. **Test transition** starts the selected
scene, then requests an immediate, beat, or bar transition to another scene
using `setMusicState`. The status line reports a scheduled or analysis-pending
transition.

Audition is limited to three seconds for a cue and six seconds for
a scene; the cue play request uses volume 0.6. It never runs your module's
top-level code. A cue with a computed Source or settings that cannot be reproduced
statically has its Play button disabled.

Scene audition omits the generated
analysis catalog; when no authored tempo exists, a beat/bar request can report
`analysis-pending`. An effect rejected by the current LÖVE runtime is reported
in the status line. Audition is an editing aid, not a measurement of the live
game's mix.

**Stop audition** terminates the child process. Editing an audio declaration
or changing an audio asset stops playback and refreshes the visible view. A
hidden view refreshes when reopened. Selection is
retained when the item still exists. A failed request offers **Retry**. A
trusted workspace and a configured LÖVE executable are required. Use
`snapshot()` in your game for runtime voice counts and bus state.

During an opt-in inspected development run, **Audio systems** in the Runtime
Inspector shows the bus and music snapshot along with up to 64 active cue
records. Select a running system to see effective gain, active voices, and
started/stolen/rejected counts. Its **Open static Audio Workbench** action
returns to authored cues and scenes. Inspection uses the editor's temporary
launcher and is absent from packaged games.

## Render A Short Cue With Code

For a short sound effect, use the typed `AudioDesign` global. Render once
during setup, keep the returned static `Source`, and pass it to an audio cue.
Tua emits `require("tua.audio.design")` and copies the helper into the build
only when `AudioDesign` is referenced.

```tua
local hit: Source = AudioDesign.render({
  waveform = "noise",
  duration = 0.18,
  gain = 0.35,
  seed = 7,
  envelope = { attack = 0.002, decay = 0.13, sustain = 0, release = 0.04 },
  filter = { type = "lowpass", frequency = 1400 },
})

local audio = audioSystem({ cues = { enemyHit = { source = hit } } })
```

Supported waveforms are `sine`, `triangle`, `square`, `saw`, and `noise`.
Square, saw, and triangle use a bounded harmonic sum; noise uses a local
deterministic seed. Duration is 0.001–2 seconds, sample rate is an integer from
22,050 to 48,000 Hz, and a render allocates at most 96,000 mono 16-bit
samples.

Optional ADSR stages must fit within the duration; the optional
offline filter is a lowpass cutoff below Nyquist. Samples are capped to the
valid range, and the returned Source can be cloned by `audioSystem` for voices.
Rendering is a setup-time operation: do not call it each frame. See the
[focused feature example](examples.md#examplesfeatures).

## Runtime Replacement

`audioSystem` lowers to `require("tuaaudio")`. Builds emit `tuaaudio.lua` plus
its signal and store dependencies only when used and never overwrite files
already supplied by the project. Replacing those files provides the same
plain-Lua runtime customization boundary as Tua's other helper runtimes.
