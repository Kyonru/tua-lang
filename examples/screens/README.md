# Screens — game flow and lifecycle

A small native LÖVE example demonstrating the optional `Screens` helper. The
title, gameplay, pause overlay and game-over screens are plain typed tables.
Each gameplay visit registers its cleanup through `ScreenVisit.defer`.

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
