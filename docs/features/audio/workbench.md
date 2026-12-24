---
icon: lucide/headphones
---

# Audio Workbench and generated cues

Inspect authored audio definitions and render short cues with code using Tua's audio tools.

[← Audio overview](index.md)

## Audio Workbench {#audio-workbench}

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

## Render A Short Cue With Code {#render-a-short-cue-with-code}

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
[focused feature example](../../getting-started/examples.md#examplesfeatures).
