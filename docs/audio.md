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

Cues play one or more voices. Buses group their volumes and limits, and music
scenes group synchronized layers. The configuration below routes the jump cue
and exploration music through the same master bus.

```mermaid
flowchart LR
    Jump["Jump cue"] --> SFX["sfx bus"]
    Base["Exploration base"] --> Music["music bus"]
    Drums["Exploration drums"] --> Music
    SFX --> Master["master bus"]
    Music --> Master
```

The larger configuration below also needs the named music assets and the
`generated.audio.catalog` module produced by the
[audio-analysis pipeline](audio/analysis.md#cached-audio-analysis). The analysis catalog is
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

**Feature tour.** The tour declares audio cues and generates a short static sound. Use
the audio-system example for listening. Open
[`audio.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/audio.tua),
[`audio_design.tua`](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/audio_design.tua).
See the [build and run instructions](examples.md#examplesfeatures).

## Choose a guide

| Task | Read next |
| --- | --- |
| Control voices, bus volumes, fades and music | [Playback, buses and music](audio/playback.md) |
| Generate timing and audio metadata | [Cached audio analysis](audio/analysis.md) |
| Inspect authored audio and synthesize cues | [Audio Workbench and generated cues](audio/workbench.md) |
| Look up methods, options and events | [Audio API reference](audio/reference.md) |

## Section links

Find a specific section or follow an older bookmark.

??? info "Playback, buses and music"

    - <span id="voices-limits-and-fades"></span>[Voices, Limits, And Fades](audio/playback.md#voices-limits-and-fades)
    - <span id="music-scenes"></span>[Music Scenes](audio/playback.md#music-scenes)
    - <span id="effects-and-positioning"></span>[Effects And Positioning](audio/playback.md#effects-and-positioning)

??? info "Cached audio analysis"

    - <span id="cached-audio-analysis"></span>[Cached Audio Analysis](audio/analysis.md#cached-audio-analysis)
    - <span id="built-in-analyzer"></span>[Built-In Analyzer](audio/analysis.md#built-in-analyzer)
    - <span id="generated-files-and-runtime-cost"></span>[Generated Files And Runtime Cost](audio/analysis.md#generated-files-and-runtime-cost)
    - <span id="command-analyzer"></span>[Command Analyzer](audio/analysis.md#command-analyzer)

??? info "Audio Workbench and generated cues"

    - <span id="audio-workbench"></span>[Audio Workbench](audio/workbench.md#audio-workbench)
    - <span id="render-a-short-cue-with-code"></span>[Render A Short Cue With Code](audio/workbench.md#render-a-short-cue-with-code)

??? info "Audio API reference"

    - <span id="audio-api"></span>[Audio API](audio/reference.md#audio-api)
    - <span id="system"></span>[System](audio/reference.md#system)
    - <span id="play-options"></span>[Play Options](audio/reference.md#play-options)
    - <span id="voices"></span>[Voices](audio/reference.md#voices)
    - <span id="events"></span>[Events](audio/reference.md#events)
    - <span id="runtime-replacement"></span>[Runtime Replacement](audio/reference.md#runtime-replacement)
