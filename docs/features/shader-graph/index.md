---
icon: lucide/workflow
---

# Shader Graph

Build a water ripple, a hit flash, a procedural sky or a custom texture effect
with nodes in VS Code. Shader Graph turns your LÖVE GLSL file into a visual
network of calculations. You can connect values, tune parameters and preview
the results while keeping the GLSL text open beside the graph.

The saved shader is ordinary GLSL. Your game loads it with the usual
`love.graphics.newShader` call or Tua's `shader` asset helper. No graph runtime
is required, and you can use Shader Graph with an existing Lua game.

!!! tip "Before you start"
    Install the [Tua extension for VS Code](../../getting-started/installation.md). To run an effect
    in your game, you also need LÖVE. Use a trusted workspace for external
    shader validation.

## What you can make

| Animated scene | SDF shapes | Halftone and noise |
| :---: | :---: | :---: |
| [![Astronaut at sunset with a water reflection](../../assets/shader-graph/astronaut.png)](editing.md#build-and-reuse-a-named-vector) | [![Glowing eclipse with an orbital satellite](../../assets/shader-graph/eclipse.png)](nodes.md#eclipse-example) | [![Procedural sunset with a halftone screen](../../assets/shader-graph/screen-print.png)](nodes.md#screen-print-example) |
| [Astronaut](editing.md#build-and-reuse-a-named-vector) | [Eclipse](nodes.md#eclipse-example) | [Screen print](nodes.md#screen-print-example) |

These stills come from the actual feature-tour shaders rendered by stock
LÖVE at 1.5 seconds. Each example links to the workflow and runnable demo.

| Effect | Start with |
| --- | --- |
| Moving water or a waving sprite | Wave, UV transforms and Time |
| Damage feedback and outlines | Hit Flash, Sprite Outline and color nodes |
| A procedural background | Noise, pattern masks and halftones |
| Circles, crescents and shape outlines | Signed distance fields (SDF) |
| A sprite with simulated depth | Billboard UV, Fake Depth Shade and Billboard Shadow |
| Mesh deformation | Vertex Wave or a custom vertex stage |

Start with the walkthrough below, or go straight to the [node and preset reference](nodes.md).

## How a graph works

A shader runs on the GPU when LÖVE draws something. The pixel shader's
`effect()` function calculates the color of each pixel. Its inputs include
the sprite image, texture coordinates (UV), screen coordinates and the tint
from the draw call.

In the graph, each card represents a value or operation. Wires carry results
from output sockets to input sockets.

```mermaid
flowchart LR
    UV["Texture Coords (vec2)"] --> Sample["Sample Texture"]
    Image["Sprite Image"] --> Sample
    Sample --> Tint["Multiply Color"]
    Color["Tinted Color"] --> Tint
    Tint --> Output["Fragment Output (vec4)"]
```

This is the data flow of a shader that samples a sprite and multiplies the
sample by its draw tint. The corresponding GLSL is small enough to read
alongside the graph.

```glsl
vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen)
{
    return Texel(texture, uv) * color;
}
```

Each wire has a value type. Scalars are amber, `vec2` values are green,
`vec3` values are blue and `vec4` values are purple. For example, UV is a
`vec2`, and the returned RGBA color is a `vec4`. A matching type is the
first requirement for connecting two sockets. Tua also checks scope and
shader stage.

## Edit a shader in Shader Graph

Try the runnable wave example from [examples/features](https://github.com/Kyonru/tua-lang/tree/main/examples/features).
Its [wave.glsl](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/assets/wave.glsl)
shader shifts the horizontal texture coordinate with a sine wave.

### 1. Open the example

Open `examples/features` in VS Code. In `src/shaders.tua`, place the cursor
on the `"assets/wave.glsl"` path and run **Tua: Open Shader Graph** from the
command palette.

Alternatively, open `src/assets/wave.glsl` and choose **Reopen Editor With…
→ Shader Graph**. Keep the text editor beside the graph to see changes as
you work. Both views share the same unsaved document.

[![The wave shader graph showing the time uniform, sine calculation, multipliers and fragment output](../../assets/shader-graph/graph-wave.png)](../../assets/shader-graph/graph-wave.png)

*The wave shader opened in the VS Code Shader Graph editor. Click the screenshot to inspect the full-size graph.*

### 2. Understand the effect

Find the **Sine** operation and follow its output to **Multiply**, then to
the texture coordinate used by **Texel**.

```glsl
extern number time;

vec4 effect(vec4 color, Image texture, vec2 texture_coords, vec2 screen_coords)
{
    vec2 uv = texture_coords;
    uv.x += sin(uv.y * 20.0 + time) * 0.01;
    return Texel(texture, uv) * color;
}
```

`20.0` controls how the wave varies vertically across the sprite, `time`
moves the wave, and `0.01` controls the horizontal displacement.

### 3. Change a value and preview it

1. Click the number field holding `0.01` and enter `0.02`. Press Enter or
   click away to apply. Escape cancels an unapplied field edit.
2. Open the **Preview** tab to see the finished pixel color. Use **Time**
   to play or pause the animation, and choose a project image in **Scene**
   to preview the effect on a sprite.
3. Check the GLSL in the text split. The multiplier is now `0.02`, so the
   wave has twice its original displacement.
4. Undo in VS Code to restore the previous value.

You can also drag the number left or right to tune it while previews update.
Release to apply one undoable edit. See [preview controls and limitations](workspace.md#preview-rendered-values).

### 4. Add a node

Press **Shift+A** to open the palette. Search for **Sine** and place it on
empty canvas. Set its **Angle** to `0.5`.

The new card is a *draft*. Connect its output to **B** on the Multiply card
that holds `0.01`. This replaces that value with `sin(0.5)` in GLSL.
Undo to restore the wave.

Drafts let you build a chain of operations before applying it. They enter
the shader when you connect the chain to a supported input. Unconnected
drafts are discarded when the document closes.

### 5. Run the effect in LÖVE

Save the shader and run these commands from `examples/features`.

```bash
tua build
love build --wave
```

![Transparent sprite sheet displaced by the wave shader](../../assets/shader-graph/wave.png){ width="320" }

The example draws the player sprite with a moving wave. The still above
preserves the sprite sheet's transparent background. Save your next edit
and rebuild so the example's ShaderScan loader can reload the changed GLSL
in the build directory. See [shader loading and hot reload](../../tooling/shaders.md#split-shader-source-across-files)
for the runtime workflow.

## Create an effect from scratch

Open an empty `.glsl` file in Shader Graph and choose **Start fragment**.
This creates a pass-through pixel shader. You can then add a calculation
from the palette and connect its result to **Fragment Output**.

For a faster starting point, open **Presets**, choose an effect (for example
**Hit Flash**) and inspect the proposed code. Choose **Replace shader** to
apply the template. On an existing shader, **Place draft** or **Apply to
Texel** can introduce a pixel effect without replacing the entire file.

See [preset workflows](nodes.md#start-from-a-preset-or-apply-one-to-a-sample)
for supported insertion targets and texture requirements.

## Control an effect from game code

A value hardcoded in GLSL stays the same until you edit the shader. To change
it during gameplay, expose it as an `extern` (a uniform supplied by your game).

The wave example declares `extern number time;`. Its game code sends elapsed
seconds before drawing. Here is a standalone version using the same assets
in the feature tour. Put these callbacks in your LÖVE entry point.

```tua
local wave: Shader
local player: Image

function love.load()
  wave = shader "assets/wave.glsl"
  player = image "assets/player.png"
end

function love.draw()
  wave:send("time", love.timer.getTime())
  love.graphics.setShader(wave)
  love.graphics.draw(player, 20, 20)
  love.graphics.setShader()
end
```

Reset the active shader with `love.graphics.setShader()` after drawing so
subsequent draw calls use the default shader again.

In the graph, use **Inspector → Controls → Expose as extern** on a supported
local default, or **+ Parameter** to declare another input. Review the
GLSL change and send the new value from your game. Tua checks supported
uniform names and values and offers completion for them.

See [edit values and expose parameters](editing.md#edit-values-and-expose-parameters)
for binding management, textures and renaming.

## What gets saved?

| Item | Where it lives |
| --- | --- |
| Connected calculations, helpers and extern declarations | The ordinary GLSL document |
| Unconnected drafts | The open editor session |
| Shared positions, node notes and preview test sets | Optional `.tuashader` layout under `shader-graphs/` |
| Game runtime values | Your Lua or Luau code |

Text and graph edits share VS Code undo and redo. The compact graph supports
typed expressions it can safely edit. Switch to **Syntax** or the source
editor for arbitrary GLSL and control flow.

!!! note "Preview your effect in the game"
    Editor previews render shader values with WebGL using LÖVE 11.5 GLES
    shader code. They have their own sprite, time, scene and uniform values.
    Test the saved effect in stock LÖVE with your actual game inputs and
    target graphics driver before shipping it.

## Continue learning

| I want to… | Read next |
| --- | --- |
| Wire operations, add parameters, edit or copy calculations | [Build and edit a graph](editing.md) |
| Tune values visually, track a wire, organize a large graph | [Canvas and previews](workspace.md) |
| Pass vertex values to pixels or share a calculation | [Stages and reusable functions](stages.md) |
| Understand preset behavior, masks, distortion or color math | [Nodes and presets](nodes.md) |
| Load a shader, validate it or hot reload it in the game | [Shaders](../../tooling/shaders.md) |

For more runnable effects, see the [feature tour shader examples](https://github.com/Kyonru/tua-lang/blob/main/examples/features/README.md).
