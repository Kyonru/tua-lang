# Beacon Run

Recover three signal cells from each of two stations, avoid the pursuing
drones, and reach the gate. A pulse stuns nearby drones for a short time.

```sh
tua check
tua build
love build
```

| Input | Action |
| --- | --- |
| Enter | Start, advance dialogue, or retry |
| 1 / 2 | Dialogue reply |
| WASD / arrows | Move |
| Space | Stun nearby drones |
| Esc | Pause / resume |
| R | Restart the station |
| T | Return to title from pause or results |
| C | Continue from station two after unlocking it |

## How it works

- `flow.tua` coordinates the title, briefing, loading, gameplay, pause and
  result screens. Each level visit owns its asset view and cleanup callbacks.
- `level.tua` uses a fixed 120 Hz simulation, an independent timer group, audio
  cues and simple circle collision. Gameplay pauses independently of the UI.
- `briefing.tdialogue` is an authored branching conversation.
- `profile.tua` saves completed stations and best score with a versioned
  contract. Incompatible or damaged saves remain untouched.
- `library.tua` holds the shared asset manager.

Run `tua dev` to develop with hot reload. Run `tua package` for
`dist/beacon-run.love`, which includes the referenced optional runtimes.
The title and pause UI use the same shared font. Closing a level stops its
audio, clears its timers and releases its scoped resources.

## Qualification

The bundled smoke mode completes both levels, loses and retries a game,
restarts repeatedly, pauses, reads back its save and checks the cleanup counts.
Use the repository's framework qualification runner for a fresh local test
identity and archive verification.

Manrope is included under its SIL Open Font License. The short audio cues
reuse original CC0 tones from the Arena tutorial.
