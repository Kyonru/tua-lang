---
icon: lucide/tags
---

# Utterance metadata

Attach expressions, timing, notifications, chatter and recorded voice cues to a line.

[← Dialect And Semantics overview](../dialect.md)

## Utterance metadata {#utterance-metadata}

These directives attach to the preceding utterance, before choices or the next
utterance. They do not need text IDs. Metadata may follow a terminal utterance.

### `@expression` — Character expression {#expression-character-expression}

**Definition:** Selects an expression declared on the imported speaker, at most
once per utterance. The renderer chooses how to display it.

**Example:**

```text
// @id harbor.concern
Cast.Guide: Something is wrong.
@expression worried
```

### `@timing` — Hold and fade hints {#timing-hold-and-fade-hints}

**Definition:** Specifies finite, nonnegative hold and fade durations in seconds,
at most once per line. The host may honor the hints; they do not implement
automatic advancement or fading.

**Example:**

```text
// @id harbor.notice
: A ship approaches. (end)
@timing hold 3 fade 0.35
```

### `@event` — Named notification {#event-named-notification}

**Definition:** Schedules a legacy notification with a finite, nonnegative delay.
`shown` starts timing when entering the line; `revealed` starts when the host
first reports full text reveal. Optional quoted string payloads default to empty.

**Example:**

```text
@event shown 0.2 portrait.pulse
@event revealed 0.25 sound.play "welcome"
@event shown 0 pulse [id:harbor.pulse] "soft"
```

The last form supplies an explicit event identity, requires `@document`, and
places `[id:…]` before the optional payload.

### `@emit` — Typed notification {#emit-typed-notification}

**Definition:** Schedules a notification validated against an imported
`@events` registry. Requires `@document`, an explicit event ID and a matching JSON
record. Accepts the same `shown` and `revealed` anchors as `@event`.

**Example:**

```text
@emit shown 0 reward [id:harbor.reward] {"coins":10}
```

### `@speech` — Character chatter {#speech-character-chatter}

**Definition:** Describes the chatter profile for a line. `character` selects the
imported speaker's required shared profile, `off` requests no chatter, and a
complete JSON profile overrides the shared one. The host owns the audio playback.

**Examples (alternative directives for one line):**

```text
@speech character
```

```text
@speech off
```

```text
@speech {"sampleSet":"guide.soft","pitchMin":0.8,"pitchMax":1.0,"variation":0.1,"gain":0.3,"minCueInterval":0.2,"cadence":"word"}
```

Explicit silence does not disable a separately authored recorded voice cue.

### `@voice` — Recorded voice cue {#voice-recorded-voice-cue}

**Definition:** Describes a logical recorded voice ID, source locale and fallback
policy (`silent` or `source`). Optional `mixSpeech` controls whether chatter can
play alongside a recording. Does not load or play audio itself.

**Example:**

```text
@voice {"cue":"guide.hello","sourceLocale":"en","fallback":"silent"}
```

A line can contain up to 64 events. `shown` and `revealed` are separate clocks;
metadata is not carried over to the next line. `@speech` and `@voice` can each
occur once per line. JSON action/event payloads must be records, reject duplicate
keys and `null`, and are validated against their typed contracts. The host owns
actual effects, asset loading, sound playback and animation.

See [event timing and payloads](../events-and-actions.md#schedule-custom-events),
[expressions](../characters-and-audio.md#select-character-expressions), and
[voice and speech profile fields](../characters-and-audio.md#describe-voices-and-character-chatter)
for exact payload shapes, ranges and host behavior.
