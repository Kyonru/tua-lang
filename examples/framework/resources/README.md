# Typed resources

A harbor screen and a lighthouse screen share one resource manager. Each
screen gets its own view through `assets:scope(visit:child())`, so leaving a
screen releases what it loaded.

| File | Job |
| --- | --- |
| `src/main.tua` | Registers the screens and forwards LÖVE callbacks. |
| `src/library.tua` | The game's one manager. It survives a hot reload. |
| `src/flow.tua` | Owns the stack and decides which screen comes next. |
| `src/screens/` | One file per screen: harbor and lighthouse. |
| `src/state.tua` | The open screens' views and the loading job. |
| `src/smoke.tua` | The automatic run described below. |

```sh
tua build
love build
```

- **Space** plays the current screen's own copy of the sound.
- **Enter** opens the lighthouse over the harbor. It loads its files one per
  frame with a progress bar. The image and the font sizes the harbor already
  holds are shared, so only the rest load.
- **Escape** returns to the harbor. The lighthouse's sound and shader are
  released; the harbor's image and sound keep working.
- **R** retries if a file failed to load.

## Verify

```sh
tua fmt --check
tua build
TUA_ASSETS_SMOKE=1 love build
```

The smoke run checks sharing, loading, release on leaving and on closing,
prints timing and memory measurements, and exits.

The font is Manrope under the bundled SIL Open Font License. The texture,
sound and shader are reused from the repository's existing examples.
