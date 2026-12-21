# Screens — game flow and lifecycle

A small native LÖVE example demonstrating the optional `Screens` helper. The
title, gameplay, pause overlay and game-over screens are plain typed tables.
Each gameplay visit registers its cleanup through `ScreenVisit.defer`.

| File | Job |
| --- | --- |
| `src/main.tua` | Registers the screens and forwards LÖVE callbacks. |
| `src/flow.tua` | Owns the stack and decides which screen comes next. |
| `src/screens/` | One file per screen: title, game, pause and game over. |
| `src/session.tua` | Round data shared by the screens. It survives a hot reload. |
| `src/ui.tua` | Shared text styles. |
| `src/smoke.tua` | The automatic run described below. |

Screens call `flow.play(1)` or `flow.pause()` and never require each other, so
there is no module cycle. To add a screen, create its file, add it to `Routes`
in `flow.tua` with a function that opens it, and register it in `main.tua`.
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

The moving marker stops under the pause overlay and timer progress resumes on
the next update. A round ends after six simulated seconds. The game pauses
when focus is lost and requires an explicit resume.

## Verify

```sh
tua fmt --check
tua check
tua build
TUA_SCREENS_SMOKE=1 love build
```

The native smoke path draws the pause overlay, verifies elapsed gameplay time,
consumes the resume press, restarts 100 times, quits to the title from the pause
overlay, switches to the game-over screen, starts another round and closes the
stack. It exits after a successful run.

See the [Screens guide](../../docs/screens.md) for methods, hook order, cleanup
and failure recovery.
