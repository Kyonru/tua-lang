---
icon: lucide/cpu
---

# Tua GPU plan

**Proposed.** Let game developers write a shader in standard Luau, check its
uniforms from game code and inspect the GLSL that stock LÖVE runs. The first
experiment is a port of the feature tour's wave effect. All API names and
examples below are design sketches.

[YotsubaShader](https://github.com/KMemphis/YotsubaShader) inspires the
separation of shader authoring, target generation and typed game bindings.
Start with one target and keep [handwritten GLSL](../tooling/shaders.md) available
alongside Luau shaders in the same project.

## Author a wave effect

In `shaders/wave.luau`, the fragment function receives pixel inputs from
LÖVE and a record of uniforms supplied by the game.

```luau
type Uniforms = {
  time: number,
  amplitude: number,
  frequency: number,
}

return GPU.fragment(function(pixel: GPU.Pixel, u: Uniforms): GPU.Vec4
  local uv = pixel.uv
  local offset = math.sin(uv.y * u.frequency + u.time) * u.amplitude
  local position = GPU.vec2(uv.x + offset, uv.y)
  return GPU.sample(pixel.texture, position) * pixel.color
end)
```

The compiler would translate each uniform field into a declaration and map
the pixel inputs to LÖVE's `effect` arguments. The expected output is readable
GLSL that can be inspected independently.

```glsl
extern number time;
extern number amplitude;
extern number frequency;

vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen)
{
    float offset = sin(uv.y * frequency + time) * amplitude;
    vec2 position = vec2(uv.x + offset, uv.y);
    return Texel(texture, position) * color;
}
```

With generated bindings in milestone G3, a game could load the shader after
graphics initialization and pass one complete set of uniforms per draw.
This excerpt assumes the game already owns the sprite and elapsed time.

```luau
local Wave = require("shaders.wave")
local wave = Wave.new()

local function draw(player: Image, elapsed: number)
  wave:set({
    time = elapsed,
    amplitude = 0.01,
    frequency = 20,
  })
  love.graphics.setShader(wave.shader)
  love.graphics.draw(player, 100, 100)
  love.graphics.setShader()
end
```

Derive the setter's type and emitted `Shader:send` calls from the same uniform
declarations. Renaming `frequency` should flag the old call site immediately,
even before a build. Keep the native `Shader` accessible for ordinary drawing.

## Compiler boundaries

- Recognize a top-level return of the built-in `GPU.fragment` by its resolved
  identity in either `.tua` or `.luau`. Leave a project's own `GPU` table alone.
  Use the [shared Luau frontend](../project/architecture.md) and generated definitions
  for pixel inputs, vector types, operators and intrinsic functions.
- In `tua-core`, validate the reachable shader code and lower it into a typed
  intermediate representation (IR). Keep source ranges for operations,
  uniform fields and stage inputs. Generate GLSL, uniform metadata and the
  game module interface from this representation without running project code.
- In shader functions, map `number` to shader floating-point arithmetic.
  Document precision and rounding differences from host Luau. Treat vectors
  as values and define component-wise multiplication explicitly. Diagnose
  unsupported operations at their Luau expressions, including dynamic table
  access, metatables, recursion, runtime captures, allocation and host calls.
  Leave ordinary game functions unchanged.
- Let `tua-cli` write generated shader assets and Lua modules under the build
  root. Reject output collisions with authored assets. Emit no shader callback
  into game Lua and add no runtime dependency to projects without GPU modules.
- Reuse the existing [shader validation and editor workflow](../tooling/lsp/shaders.md).
  Map validator errors through generated GLSL to the original Luau ranges.
  Keep validation processes in the CLI, stale-result rejection in the LSP and
  presentation in VS Code.

## Milestones and acceptance

### G1 · Render one fragment shader

- [ ] Compile the wave example using locals, scalar math, vector construction,
  component reads, texture sampling and draw tint. Load the emitted GLSL
  through `love.graphics.newShader` before introducing generated bindings.
- [ ] Compare against `examples/features/src/assets/wave.glsl` in stock LÖVE.
  Render the same image into matching canvases at several fixed times with
  amplitude 0.01 and frequency 20. Include a nonwhite tint and transparency.
  Record the renderer, pixel tolerance and maximum observed difference.
- [ ] Check deterministic output, a source-located error for a host call,
  a shadowed `GPU` name, an asset collision and unchanged output for a game
  with no GPU modules. Report headless compilation and rendered parity separately.

### G2 · Reuse shader functions

- [ ] Add typed helpers, conditionals, statically bounded loops and shared
  modules imported through literal `require` calls. Resolve dependencies with
  the project module graph. Reject cycles and unbounded work at the source.
- [ ] Build a glowing ring from shared distance and glow functions. Change a
  helper and verify that each dependent shader updates.

### G3 · Check game bindings and reload safely

- [ ] Generate the module used above. Test missing, renamed and mistyped
  uniforms in `tua check` and unsaved editor buffers. Verify completion, hover
  and navigation to the original field, including through imported modules.
- [ ] Map a validation failure inside a shared helper back to its file and
  line. Reuse [ShaderScan](../tooling/shaders.md#reload-a-shader-during-development)
  for development reloads. Preserve the last working shader on failure,
  restore compatible uniforms on success and test the packaged game.

### G4 · Inspect the effect in the editor

- [ ] Show generated GLSL and a read-only [Shader Graph](../features/shader-graph/index.md)
  with navigation to Luau. Keep Luau authoritative and preserve existing
  graph editing for handwritten GLSL.
- [ ] Preview the wave with adjustable uniforms using the existing preview
  controls. Test rapid edits, invalid source and recovery so an older render
  cannot appear as the current result.

### G5 · Add a vertex stage

- [ ] Define matrix operations and typed varyings between vertex and fragment
  functions. Render a deformed mesh and diagnose mismatched stage interfaces
  at their declarations.

### G6 · Evaluate further targets

- [ ] Consider standalone GLSL ES, WGSL and SPIR-V against concrete host
  requirements. Evaluate compute separately on hosts that support it.
  Require a runnable example, target validation and output comparisons for
  each proposed expansion.
