# Game starter

Copy this directory to a new location and open it as a Tua project.
The game polls named `input()` controls once per frame and passes the
direction to a 120 Hz `FixedStep` simulation. LÖVE handles drawing.

```sh
tua check
tua build
love build
```

Use A/D or Left/Right to move the dot. Update the fixed-tick callback and
draw function as you add game behavior. Run `tua dev` while developing,
or `tua package` to make a portable `.love` archive.

For a new empty project instead, run `tua init` in the new directory.
For a complete multi-screen game, see [Beacon Run](../../games/beacon-run/README.md).
