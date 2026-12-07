# 5. Import a static Kenney model

Continue from [chapter 4](route-the-enemy.md). Add a colored crate beside the
ramp. You'll import the art, fit it to a box, and use that box for collision
and camera clearance.

## 1. Prepare the crate and its texture

Download Kenney's CC0 [Prototype Kit](https://kenney.nl/assets/prototype-kit)
from Kenney's [OpenGameArt upload](https://opengameart.org/content/prototype-kit).
Keep the ZIP for the next chapter. This crate uses two files inside the ZIP.

```text
Models/GLB format/crate-color.glb
Models/GLB format/Textures/colormap.png
```

Save [`prepare_kenney.py`](https://github.com/Kyonru/tua-lang/blob/main/examples/tutorials/courtyard-3d/tools/prepare_kenney.py) as
`tools/prepare_kenney.py` in your courtyard project. From the project root,
run the command below with the path to your downloaded ZIP. Python 3.9 or later
is needed for the import workflow.

```sh
python3 tools/prepare_kenney.py /path/to/kenney_prototype-kit.zip crate-color
```

The script writes `models/crate-color.glb`, `models/Textures/colormap.png`
and `models/License.txt`. The model points to its texture relative to the GLB,
so keep the `Textures` directory and its capitalization. The script removes
the identity `KHR_texture_transform` declaration on the base-color texture.
This version of the importer expects plain `TEXCOORD_0` UVs, and that
declaration already leaves them unchanged. The mesh data and texture pixels
are preserved. You can also copy these prepared files directly from the
[complete example](https://github.com/Kyonru/tua-lang/tree/main/examples/tutorials/courtyard-3d/models).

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

## 3. Give the visible crate a collider

Create `src/props.tua`. A box with `visible = false` still blocks queries and
movement. `fitBox` fits the imported model's bounds to that same box, including
the model's pivot. This crate is square on each axis, so the uniform box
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
approach the crate on the left of the ramp as seen from spawn. Push into its
face and then walk around it. The player stops at the visible crate and can
still cross the ramp seam. **G** and **R** still let you reroute and restart
the enemy. **Esc** quits.

If the texture can't be found, compare its relative path and capitalization
with the asset layout above. For more formats, buffer sidecars, and importer
options, see [Static Scene3D models](../../asset-pipelines.md#static-scene3d-models)
and the [model reference](../../experimental-3d/reference.md#models-and-playback).

[Next chapter](animate-an-imported-enemy.md) · [Series overview](index.md)
