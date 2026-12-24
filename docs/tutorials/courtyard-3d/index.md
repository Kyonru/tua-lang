---
icon: lucide/footprints
---

# Move a player and route an enemy in 3D

Build a courtyard from procedural geometry, then walk up its ramp, jump from
its platform and switch between first and third person. An enemy crosses the
yard through an open gate and takes the long way when you close it. Then import
a textured cargo box and an animated enemy from Kenney's Prototype Kit.

## Chapters

| Chapter | What you can play |
| --- | --- |
| [1. Build a walkable courtyard](build-the-courtyard.md) | Open and close a gate beside a ramp and raised platform. |
| [2. Move one character](move-the-player.md) | Walk into a wall, climb the ramp, jump, and step off the platform. |
| [3. Switch camera views](switch-camera-views.md) | Walk in first person or follow the same character in third person. |
| [4. Give an enemy a route](route-the-enemy.md) | Watch an enemy take the direct path or detour around the gate. |
| [5. Import a static Kenney model](import-static-models.md) | Place a textured crate and use the same box for its collider. |
| [6. Animate an imported enemy](animate-an-imported-enemy.md) | Blend between idle and walk clips using the routed enemy's movement. |

Work through the chapters in order. The first four need no art downloads.
For chapters 5 and 6, use the models in the example or extract them from
Kenney's ZIP. The model importer needs Python 3.9 or later.

## Set up the project

Install LÖVE 11 and [build the Tua CLI from source](../../getting-started/installation.md#build-the-cli-from-source).
Use the repository checkout that contains these tutorial pages and
`examples/3d/courtyard-3d`. From its root, build the compiler and put it on
your shell's path. These commands are for a POSIX shell.

```sh
cargo build --release --locked -p tua-cli
export PATH="$PWD/target/release:$PATH"
```

Scene3D is experimental. The version number alone does not identify a build with
this feature. Use `tua --version --json` to check the build revision. In a separate,
empty project directory, run `mkdir src` and create this file beside it.

```toml title="tua.toml"
language = "luau"
source = "src"
out = "build"
target = "love11-luajit"

[scene3d]
enabled = true
```

Before starting Chapter 1, save this probe as `src/main.tua`.

```tua
local world = Scene3D.world()
world:release()
```

```sh
tua build
ls build/tuascene3d.lua
```

If the file is missing, check which `tua` executable your shell found and
confirm the opt-in above.
Chapter 1 replaces the probe with the courtyard.

After each chapter, run these commands from the directory containing `tua.toml`.
Quit the game before starting the next chapter.

```sh
tua check
tua build
tua dev
```

The [complete courtyard example](https://github.com/Kyonru/tua-lang/tree/main/examples/3d/courtyard-3d)
contains the completed game and its Kenney models. The [Scene3D API reference](../../features/experimental-3d/reference.md)
and [options and results](../../features/experimental-3d/records/index.md) cover signatures and fields.
