---
icon: lucide/box
---

# 5. Import a static Kenney model

Continue from [chapter 4](route-the-enemy.md). Add a textured cargo box beside the
ramp. You'll import the art, fit it to a box, and use that box for collision
and camera clearance.

## 1. Extract the model and its texture

Download Kenney's CC0 [Prototype Kit](https://kenney.nl/assets/prototype-kit)
from Kenney's [OpenGameArt upload](https://opengameart.org/content/prototype-kit).
Keep the ZIP for the next chapter. The cargo box uses two files inside the ZIP.

```text
Models/GLB format/crate-color.glb
Models/GLB format/Textures/colormap.png
```

Extract the GLB to `models/crate-color.glb` and the PNG to
`models/Textures/colormap.png`. From the project root, you can use `unzip`
with the path to your downloaded ZIP.

```sh
mkdir -p models/Textures
unzip -p /path/to/kenney_prototype-kit.zip 'Models/GLB format/crate-color.glb' > models/crate-color.glb
unzip -p /path/to/kenney_prototype-kit.zip 'Models/GLB format/Textures/colormap.png' > models/Textures/colormap.png
```

The GLB looks for its texture under `Textures/`, so keep that spelling and
capitalization. You can also copy the files directly from
`examples/3d/courtyard-3d/models` in your checkout. The Tua importer
needs Python 3.9 or later.

## 2. Register the static pipeline

Append this block to the root `tua.toml`.

```toml title="tua.toml"
[[asset_pipelines]]
name = "crate"
builtin = "scene3d-model"
inputs = ["models/crate-color.glb", "models/Textures/colormap.png"]
output = "src/generated/crate"
options = { source = "models/crate-color.glb" }
```

These paths are relative to the project root. Declare the color map in
`inputs` so changing just the texture triggers a fresh import. Use the
generated output path to form the module name. Here `src/generated/crate`
gives `require("generated.crate.model")`. Edit the model inputs and
`tua.toml` when changing the import. Tua regenerates the contents of
`src/generated/`.

## 3. Give the cargo box a collider

Create `src/props.tua`. A box with `visible = false` still blocks queries and
movement. `fitBox` fits the imported model's bounds to that same box, including
the model's pivot. This model is a cube, so the uniform box
preserves its proportions.

```tua title="src/props.tua"
local function create(world)
  local crate = require("generated.crate.model").load()
  local box = {
    center = { x = 3.8, y = 0.4, z = -1.7 },
    size = { x = 0.8, y = 0.8, z = 0.8 },
    visible = false,
    layer = "cover",
  }
  world:addBox(box)
  local pose = crate:fitBox(box)

  local function draw(frame)
    crate:draw(frame, pose)
  end

  local function release()
    crate:release()
  end

  return { draw = draw, release = release }
end

return { create = create }
```

In `src/main.tua`, add this line just after `local runner = enemy.create(yard.world)`.

```tua
local props = require("props").create(yard.world)
```

Inside the `world:draw` callback, add `props.draw(frame)` immediately before
`runner.draw(frame)`. At the start of `love.quit`, add `props.release()` so the
shared mesh and texture are released after their final draw.

## 4. Try it in the courtyard

Run `tua check`, `tua build`, and `tua dev`. Use **WASD** and the **mouse** to
approach the crate on the right of the ramp as seen from spawn. Push into its
face and then walk around it. The player stops at the visible crate and can
still cross the ramp seam. **G** and **R** still let you reroute and restart
the enemy. **Esc** quits.

If the texture can't be found, compare its relative path and capitalization
with the asset layout above. For more formats, buffer sidecars, and importer
options, see [Static Scene3D models](../../tooling/asset-pipelines/index.md#static-scene3d-models)
and the [model reference](../../features/experimental-3d/reference.md#models-and-playback).

[Next chapter](animate-an-imported-enemy.md) · [Series overview](index.md)
