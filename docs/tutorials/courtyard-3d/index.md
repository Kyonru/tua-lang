---
icon: lucide/footprints
---

# Move a player and route an enemy in 3D

Build a courtyard from procedural geometry, then walk up its ramp, jump from
its platform and switch between first and third person. An enemy crosses the
yard through an open gate and takes the long way when you close it. Then bring in a textured crate and
an animated enemy from Kenney's Prototype Kit.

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
For chapters 5 and 6, use the prepared models in the example or reproduce them
from Kenney's ZIP with Python 3.9 or later.

## Set up the project

Install the [Tua CLI](../../installation.md) and LÖVE 11. Use a Tua build with
experimental Scene3D support. From an empty directory, run `mkdir src` and
create this file beside it.

```toml title="tua.toml"
source = "src"
out = "build"
target = "love11-luajit"

[scene3d]
enabled = true
```

After each chapter, run these commands from the directory containing `tua.toml`.
Quit the game before starting the next chapter.

```sh
tua check
tua build
tua dev
```

The [complete courtyard example](https://github.com/Kyonru/tua-lang/tree/main/examples/tutorials/courtyard-3d)
contains the completed game and its prepared Kenney models. The [Scene3D API reference](../../experimental-3d/reference.md)
and [options and results](../../experimental-3d/records.md) cover signatures and fields.
