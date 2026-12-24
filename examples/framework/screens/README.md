# Screens — game flow and lifecycle

A small native LÖVE example demonstrating the optional `Screens` helper. The
title, gameplay, pause overlay and game-over screens are plain typed tables.
Each screen creates a named `input()` player and assigns it to `controls`.
The stack forwards taps and polls active players before their screen updates.
Gameplay visits also register cleanup through `ScreenVisit.defer`.

| File | Job |
| --- | --- |
| `src/main.tua` | Registers screens and forwards update, draw and focus changes. |
| `src/flow.tua` | Owns the stack and decides which screen comes next. |
| `src/screens/` | One file per screen: title, game, pause and game over. |
| `src/session.tua` | Round data shared by the screens. It survives a hot reload. |
| `src/ui.tua` | Shared text styles. |
| `src/transition.tua` | Plays a transition between two screens. |
| `src/transitions/` | One file per effect: blob, fade, slide and wipe. |
| `src/smoke.tua` | The automatic run described below. |

Screens call `flow.play(1)` or `flow.pause()` and never require each other, so
there is no module cycle. To add a screen, create its file, add it to `Routes`
in `flow.tua` with a function that opens it, and register it in `main.tua`.
`flow.tua` starts a transition before each change, and the screens need no
transition code. `transition.tua` keeps a picture of the old screen and draws it
with the new one. Each effect uses a different drawing technique:

| Change | Effect | Technique |
| --- | --- | --- |
| Start a round | Blob | A stencil mask that grows from the centre |
| End a round | Fade | Transparency |
| Back to the title | Slide | Moving both pictures |
| Restart a round | Wipe | A scissor rectangle |

To add one, create a file in `src/transitions/` with a `duration` and a `draw`
function, then pass it to `transition.start` in `flow.tua`.

Run `tua dev` and edit `src/screens/game.tua` during a round to see it change
without losing the round.

```sh
tua check
tua build
love build
```

| Screen | Controls |
| --- | --- |
| Title | Enter to start |
| Gameplay | Escape to pause, R to restart, Space to end the round |
| Pause | Escape or Enter to resume, R to restart, T for the title |
| Game over | Enter for the next round, Escape for the title |

Try pressing Space while paused, then Enter to resume. The marker and timer
continue where they stopped. The paused Space tap cannot end the round.
The overlay uses `drawBelow` to keep the game visible while its controls are
suspended. A round ends after six simulated seconds. The game pauses
when focus is lost and requires an explicit resume.

## Verify

```sh
tua fmt --check
tua check
tua build
TUA_SCREENS_SMOKE=1 love build
```

The native smoke path draws the pause overlay, verifies elapsed gameplay time,
checks that paused taps stay out of gameplay, restarts 100 times, quits to the
title from the pause overlay, switches to the game-over screen, starts another
round and closes the stack. It exits after a successful run.

See the [Screens guide](../../../docs/features/screens.md) for methods, hook order, cleanup
and failure recovery.
