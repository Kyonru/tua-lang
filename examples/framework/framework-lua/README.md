# Framework helpers in plain Lua

This example is ordinary Lua 5.1 source. It imports the cleanup scope,
screen stack, timer, fixed-step clock and asset manager using `require`.
Tua's build copies the referenced runtimes alongside the game.

```sh
tua build
love build
```

The screen counts half-seconds on a 120 Hz simulation clock. R restarts
the visit, discarding the previous timer and resource owner. Esc quits.

The included Manrope font is licensed under the SIL Open Font License.
