---
icon: lucide/gamepad-2
---

# LÖVE assets and callbacks {#love-assets-and-callbacks}

Use the LÖVE object types, callbacks, asset factories and checked shader bindings that Tua adds to standard Luau projects.

[← Luau in Tua overview](index.md)

Tua includes built-in LOVE knowledge for common game code. Asset loader helpers
infer LOVE object types and emit ordinary LOVE API calls:

## Asset Loaders {#asset-loaders}

```tua
local player = image "assets/player.png"
local jump = sound "assets/jump.wav"
local theme = music "assets/theme.ogg"
local ui = font("assets/ui.ttf", 18)
local wave = shader "assets/wave.glsl"
local pixels = imageData "assets/player.png"
local target = canvas(320, 180)
local frame = quad(0, 0, 16, 16, 64, 64)
local batch = spriteBatch(player, 128)
local sparks = particles(player, 64)
```

Emitted Lua:

```lua
local player = love.graphics.newImage("assets/player.png")
local jump = love.audio.newSource("assets/jump.wav", "static")
local theme = love.audio.newSource("assets/theme.ogg", "stream")
local ui = love.graphics.newFont("assets/ui.ttf", 18)
local wave = love.graphics.newShader("assets/wave.glsl")
local pixels = love.image.newImageData("assets/player.png")
local target = love.graphics.newCanvas(320, 180)
local frame = love.graphics.newQuad(0, 0, 16, 16, 64, 64)
local batch = love.graphics.newSpriteBatch(player, 128)
local sparks = love.graphics.newParticleSystem(player, 64)
```

Values inferred as LOVE objects expose method completions, hover, and signature
help:

```tua
player:setFilter("nearest")
local width = player:getWidth()
jump:play()
```

Asset tooling follows lexical bindings: a local, parameter or global function
that shadows a loader such as `image` is treated as your function. Its strings
are not asset references, path suggestions or asset-file rename targets. A
shadowed `love` table is likewise excluded from native constructor metadata.
Builtin loaders keep path suggestions while their strings are unfinished.

Asset-path completion works in helpers such as `image "..."` and native LÖVE
constructors such as `love.graphics.newImage("...")`. Suggestions are filtered
by loader kind. Hover shows asset metadata, Go to Definition opens the
indexed asset, and Find All References locates checked loader calls in the
owning project. Direct LÖVE loaders in stock LuaJIT files keep their asset
navigation when the file uses LuaJIT-only syntax. Diagnostics report missing
files, unsupported formats, and loader mismatches. See
[Language Server](../../tooling/lsp/index.md) for editor behavior and limitations.

A local that holds a shader asset also checks the uniform names it is sent.
LOVE raises an error at runtime when `Shader:send` or `Shader:sendColor` names
a uniform the shader does not declare, so Tua reports `TL2013` for a literal
name that no `uniform` or `extern` declaration in the shader file matches:

```tua
local wave = shader "assets/wave.glsl" -- declares `extern number time;`
wave:send("time", love.timer.getTime())
wave:send("tim", 0) -- TL2013: did you mean `time`?
wave:send("light" .. tostring(index), color) -- needs a uniform such as `light2`
```

A name built around one value, as in `"light" .. index .. "Color"` or
`string.format("light%dColor", index)`, is expanded when the value comes from a
numeric `for` loop with literal bounds. Each generated name is checked, so a
loop that runs one step past the declared uniforms is reported:

```tua
for i = 1, 4 do -- the shader declares light1Color through light3Color
  wave:send("light" .. i .. "Color", { 1, 1, 1 }) -- TL2013: no `light4Color`
end
```

Other runtime values only require some declared uniform that fits the pattern.

LOVE also rejects a declared uniform that the shader never reads, because the
GLSL compiler removes it. Tua reports warning `TL2014` when such a uniform is
sent. For optional uniforms, use `if shader:hasUniform("time") then` around
the send. Within that branch, Tua skips `TL2014` for the same local shader
and uniform name. A reassignment or nested function ends that guarantee.
Tua still checks the name and the value type.

Tua reports error `TL2015` when a sent value is provably incompatible with the
uniform's GLSL type: scalars need numbers or booleans, vectors need component
tables, matrices accept flat tables or rows (`mat4` also accepts a LOVE
`Transform`), and texture uniforms need compatible textures or canvases.
Literal vector and matrix tables are checked for missing components;
`sendColor` requires `vec3` or `vec4` and accepts three or four components.

```tua
wave:send("time", {}) -- TL2015: time expects a number
wave:send("time", 0)  -- accepted
```

These checks preserve `any` and uncertain unions. Unknown table lengths are
not checked for component count. Numeric strings, raw `Data` sends, matrix
layout overloads, and extra values ignored by LOVE remain accepted. Texture
dimensions and raw-data sizes are not statically checked.

For optional or platform-dependent uniforms, `ShaderScan.safe_send` checks
`Shader:hasUniform` before sending. A missing or optimized-out uniform is
skipped and warned about once per shader and name; the function returns
`false`. A successful send returns `true`:

```tua
local wave = shader "assets/wave.glsl"
ShaderScan.safe_send(wave, "desktopOnlyGlow", glow)
```

Using `ShaderScan` bundles its small runtime module into the build. For
required uniforms, prefer ordinary `:send` so Tua can report misspelled names
and incompatible values directly. The optional-send behavior is inspired by
the MIT-licensed [LÖVE ShaderScan project](https://github.com/idbrii/love-shaderscan);
Tua provides its own implementation and editor integration.

The editor also completes uniform names, shows their declarations and expected
Lua values on hover, and navigates to GLSL declarations (including both stage
sections). See [shader uniform editing](../../tooling/lsp/shaders.md#shader-uniform-editing).

Names held in variables are not checked, and neither are shaders whose
uniforms come from uniform blocks or preprocessor macros.

Shader files with neither an `effect` nor a `position` entry point report
`TL2017` at their loader, including when external shader validation is disabled.
Macro-generated declarations and unsupported shader constructs are left to the
external validator. This check does not require LÖVE to be installed.

Enable `[shaders] warn_unsent = true` for the optional `TL2018` warning when a
read uniform has no traced send anywhere in the project. Uniform initializers
and unread uniforms are excluded. Returning, storing, aliasing, reassigning,
or passing a shader to unknown code suppresses this warning for that asset;
dynamic shader loading suppresses the project-wide lint. Static sends in other
files and matching dynamic-name patterns count as possible sends. This is a
conservative hint about the initial value, not proof of a rendering bug.

Literal long strings passed as the single argument to
`love.graphics.newShader([[ ... ]])` share uniform name/value checks,
completion, hover, and definition with shader assets. Definitions and compiler
errors point into the original Luau or Lua string. Metadata is built during file
analysis, so editor requests do not parse GLSL or read files. The optional
external validator runs in its existing background worker.

Concatenated/generated shader source, quoted source strings, and separate
vertex/pixel arguments are outside this inline support. Long strings containing
ordinary asset paths keep file-based behavior. The unsent-uniform lint currently
covers file assets only.

## LOVE Methods And Callbacks {#love-methods-and-callbacks}

Prefer `:` for LOVE object methods. These methods usually need `self`, and Lua
passes `self` automatically for colon calls. When a call to a known LOVE method
omits the receiver, `TL4018` suggests a colon call such as
`player:setFilter("nearest")`. Luau also checks the actual argument types.
Editor completions for LOVE methods prefer
colon-call snippets; accepting a method completion after `player.setF` can
replace the dot with `:`.

Completion after `function love.` inserts callback snippets. Known callbacks
infer unannotated parameter types, such as `dt: number` in `love.update(dt)`.
Explicit annotations take precedence, and a local `love` table keeps its own
types. Unused trailing parameters may be omitted; incompatible declarations
report `TL5006`.

Code actions can fix callback-name typos and colon calls, convert supported
constructors to helpers, add missing core callbacks, and organize imports.
See [Language Server](../../tooling/lsp/index.md) for the available editor actions.

## LOVE Color Values {#love-color-values}

Use the built-in `LoveColor` alias for shared color fields and parameters:

```tua
local background: LoveColor = { 0.1, 0.2, 0.3 }
local shadow: LoveColor = { 0, 0, 0, 0.5 }
love.graphics.setColor(background)
```

`LoveColor` is a `{ number }` alias. Supply RGB or RGBA components in LOVE's
usual 0–1 range; the type checker validates component types, but does not
enforce array length or numeric bounds.
