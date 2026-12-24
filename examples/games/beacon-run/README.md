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
- `level.tua` binds movement and pulse with `input()`. It uses a fixed
  120 Hz simulation, an independent timer group, audio
  cues and simple circle collision. Gameplay pauses independently of the UI.
- `deck.tua` draws the station, cell canisters, courier, drones, gate and HUD
  using LÖVE graphics primitives. `hud_layout.tua` uses
  [Layout](../../../docs/features/layout.md) to arrange the status and control rows
  once per level visit on the 800 × 480 canvas. `style.tua` shares the palette with the
  title, briefing and pause screens.
- `assets/shaders/screenprint.glsl` applies a colorful comic-print grade
  and selective halftone shadows to the complete frame. The screen stack shares
  one LÖVE canvas and one scoped shader across gameplay and menus.
- `briefing.tdialogue` is an authored branching conversation.
- `profile.tua` saves completed stations and best score with a versioned
  contract. Incompatible or damaged saves remain untouched.
- `library.tua` holds the shared asset manager.

Run `tua dev` to develop with hot reload. Run `tua package` for
`dist/beacon-run.love`, which includes the referenced optional runtimes.
Chakra Petch Bold and SemiBold distinguish headings, commands and HUD values.
Closing a level stops its audio, clears its timers and releases scoped resources.
Closing the screen stack releases the shared canvas and shader.

## Qualification

The bundled smoke mode completes both levels, loses and retries a game,
restarts repeatedly, pauses, reads back its save and checks the cleanup counts.
Use the repository's framework qualification runner for a fresh local test
identity and archive verification.

Chakra Petch Bold and SemiBold are included unmodified under the SIL Open Font
License from the [Google Fonts source repository](https://github.com/google/fonts/tree/main/ofl/chakrapetch).
The short audio cues
reuse original CC0 tones from the Arena tutorial.
