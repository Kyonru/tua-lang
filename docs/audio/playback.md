---
icon: lucide/music
---

# Playback, buses and music

Manage active voices, limits, priorities, fades, synchronized music, and positional or effected playback.

[← Audio overview](../audio.md)

## Voices, Limits, And Fades {#voices-limits-and-fades}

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

## Music Scenes {#music-scenes}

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

## Effects And Positioning {#effects-and-positioning}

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
