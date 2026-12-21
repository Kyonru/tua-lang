---
icon: lucide/book-open
---

# Shader Graph recipes plan

This plan adds the effects that LÖVE games use most and that Shader Graph
does not have yet. It comes from a review in December 2026 of 303 different
LÖVE shaders from 33 public projects.

The counts below come from searching names and code patterns, so treat them as
approximate. Write every recipe from scratch. Never copy a reviewed shader,
and never name its project in committed files.

| Milestone | Status | Result |
| --- | --- | --- |
| R1 | Done | Eight presets, and sample images for previews |
| R2 | Done | A **Sprite UV** node for sprite sheets, and a hint when a shader ignores `setColor` |
| R3 | Done | Bloom with its Canvas code and a finished preview |
| R4 | Done | Smaller presets, and nodes made from the R1 presets |

## What the review found

| Pattern | Shaders | Projects | Before this plan |
| --- | ---: | ---: | --- |
| Blur and bloom | 29 | 12 | Nothing |
| Scanlines, screen curve and CRT looks | about 36 | 7 | **Vignette** only |
| A light that reads a normal map | 12 | 8 | **Fake Depth Shade**, which reads no normal map |
| Moving pixels with a second image | 8 | 5 | Water presets only |
| Palettes from an image, or a fixed few colors | 10 | 5 | **Palette Swap** with three pairs |
| Radial blur and light rays | about 5 | 3 | Nothing |
| Foil, gold and rainbow shine | 4 | 3 | Nothing |

Habits that cause surprises in a game:

- 108 of 257 pixel shaders draw the sprite but never read its tint, so
  `love.graphics.setColor` does nothing.
- 52 always return an alpha of 1.0, which loses transparency.
- 55 ask the game to send a size and never use `love_ScreenSize`. Some of them
  need the size of an image, which `love_ScreenSize` does not give.
- 14 shaders in 3 projects turn sprite sheet coordinates into 0–1 coordinates
  for one sprite.

## R1 · Preset pack

Each preset works in one pass and uses the existing preset system.

- [x] **Blur**: softens in both directions. The radius is in screen pixels.
- [x] **Directional Blur**: blurs along one direction. Drawing twice, across
  and then down, gives a wide blur at a lower cost.
- [x] **CRT Screen**: curve, scanlines and soft edges. Scanlines fade out when
  they are too thin to draw, so small thumbnails do not flicker.
- [x] **Normal Map Light**: one light with ambient light, color and shine.
- [x] **Image Distort**: moves pixels by the red and green of a second image.
- [x] **Image Palette**: picks colors from an image by brightness.
- [x] **Four Colors**: the look of an old handheld, with four color pickers.
- [x] **Light Rays**: streaks from the bright parts of the sprite.
- [x] Previews use a sample image for an unsent normal map, distortion map,
  palette or noise image. White stays available.
- [x] Compare each preset with CPU reference math in stock LÖVE, alone and on
  top of another shader. Compare each preview with stock LÖVE.

## R2 · Sprite sheets and tint

- [x] **Sprite UV** and **Sheet UV** nodes turn sheet coordinates into 0–1
  coordinates for one sprite, and back. The game sends the quad as a `vec4`.
  **+ Parameter → Sprite quad** shows the Lua, and previews fill it in from
  **Scene → Quad**.
- [x] The Preview tab says when `effect()` draws the sprite but never reads its
  tint, and one click multiplies every result by it. 110 review shaders get the
  hint. Of the 105 that stock LÖVE compiles, all still compile with the fix and
  draw the same picture in white, and their colors follow the tint.
- [x] No hint for a constant alpha of 1.0. Most of those shaders are full-screen
  effects, where an opaque result is correct, and there is no safe automatic fix.

### Small follow-up

- [x] Suggest `love_ScreenSize` only when an extern clearly holds the screen
  size: a `vec2` with a screen-size name that divides screen coordinates. All
  15 review shaders that send `_ScreenSize` get the tip, and no others.

## R3 · Bloom

Bloom makes bright parts glow. It needs several draws through Canvases, so a
shader file alone is not enough: the game also needs some Lua.

### The design in short

- **One shader, drawn twice.** The first draw keeps the bright parts and blurs
  across. The second blurs down. The game then adds the result to the picture.
- **One new input.** The game sends `passDirection`: `{ 1, 0 }` for the first
  draw and `{ 0, 1 }` for the second. Threshold, radius and strength stay
  numbers in the graph.
- **The preview shows the finished glow.** When a shader has a `vec2` input
  named `passDirection`, the preview makes both draws and adds them up.
- **Copy as Lua includes the Canvas code.** It is ordinary LÖVE code, with no
  Tua helper to install.

### Tried in stock LÖVE

A trial shader ran in LÖVE 11.5 on an Apple M3 Max.

| Question | Result |
| --- | --- |
| Does a half-size Canvas look right? | Yes. With 13 samples and strength 2, a 16 px glow differs from an exact full-size blur by 1.1 levels of 255 on average, 16 at most. |
| How wide can it go? | About 16 screen pixels at half size. At 32, faint lines show next to thin bright shapes, though the average error is only 1.5. |
| What does it cost? | With 9 samples, both draws took about 0.07 ms at 1920 × 1080 and 0.2 ms at 3840 × 2160. Phones and older computers are not measured. |
| What if the game never sends `passDirection`? | The shader draws the picture unchanged. |

For a wider glow, use a quarter-size Canvas and keep the radius in the shader.
That doubles the width, and the cost does not grow.

### The preset

**Bloom** has the inputs **Direction** (`passDirection`), **Threshold** (0.6),
**Radius** (8, in pixels of the Canvas it draws to) and **Strength** (2.0).

- Threshold applies only to the first draw, and Strength only to the second.
  Neither has to be sent.
- Strength is in the shader because LÖVE limits `setColor` to 1.
- The result is always opaque, because it is light to add, not a picture.
- Adding the preset declares `extern vec2 passDirection;`, as other presets
  declare `time`.

### The Lua

```lua
local width, height = love.graphics.getDimensions()
local scene = love.graphics.newCanvas(width, height)
local across = love.graphics.newCanvas(width / 2, height / 2)
local down = love.graphics.newCanvas(width / 2, height / 2)

local function drawBloom()
  love.graphics.push("all")
  love.graphics.reset()
  love.graphics.setCanvas(scene)
  love.graphics.clear(0, 0, 0, 1)
  drawGame()

  love.graphics.reset()
  love.graphics.setShader(shader)
  shader:send("passDirection", { 1, 0 })
  love.graphics.setCanvas(across)
  love.graphics.draw(scene, 0, 0, 0, 0.5)
  shader:send("passDirection", { 0, 1 })
  love.graphics.setCanvas(down)
  love.graphics.draw(across)
  love.graphics.pop()

  love.graphics.draw(scene)
  love.graphics.setBlendMode("add")
  love.graphics.draw(down, 0, 0, 0, 2)
  love.graphics.setBlendMode("alpha")
end
```

Create the Canvases once, and again when the window changes size. A game that
uses stencils sets the Canvas with `{ scene, stencil = true }`.

### The preview

For **Pixel Color**, on its card and in the Preview tab, the renderer:

1. draws the sprite without the shader, as the game's scene,
2. draws the shader across and then down, at half size, and
3. draws the scene on black and adds the glow.

The black background matters. A glow outside the sprite has an alpha of 0, so
it would not show on the checkerboard. A **Passes** menu offers **Finished**,
**First draw** and **Second draw**, so you can see each step. Other cards show
the first draw. **Save image…** saves what the preview shows.

This is two fixed draws. Other Canvas chains stay
[out of scope](shader-graph-preview.md#out-of-scope).

### Choices not taken

| Choice | Why not |
| --- | --- |
| A separate shader for each step | Three files and graphs to keep in step, for the same picture |
| Bloom in a single draw | A wide glow needs hundreds of samples per pixel |
| A Lua bloom helper in Tua | About 20 lines of LÖVE code do the job, and you can change them |
| A list of passes you define in the editor | Too much for one effect. Revisit if a second effect needs it |

### Work

- [x] **R3A · Preset.** Add **Bloom** and let a preset declare `passDirection`.
  Compare both draws and the finished picture with CPU reference math in stock
  LÖVE.
- [x] **R3B · Preview.** Draw the finished glow and add the **Passes** menu.
  Compare each choice with stock LÖVE. A shader without `passDirection` must
  draw exactly as it does now, with no extra draws.
- [x] **R3C · Lua and example.** Make **Copy as Lua** include the Canvas code
  when the shader has `passDirection`. Add `love build --bloom` to
  `examples/features`, document the preset, and run the copied Lua in LÖVE.
- [x] Say in the preview plan that these two draws are supported.

Later, the same input can give **Directional Blur** a wide blur, with the second
draw replacing the picture instead of adding to it.

## R4 · Later

- [x] **Card Foil**: a gold or rainbow sweep that follows an input.
- [x] **Film Grain**, **Tilt Shift** and **Sharpen**.
- [x] **Color Blind View** shows what a color-blind player sees.
- [x] Nodes for the reusable parts of the R1 presets: **Curved UV**,
  **Scanlines**, **Normal Light** and **Distortion UV**. Nodes join the
  [authoring inventory](https://github.com/Kyonru/tua-lang/blob/main/editors/vscode/test/shader-graph-inventory.csv)
  only if its checks need them.

## Not planned

Full 3D lighting, shadow maps, image upscalers such as 4xBR, and screen-space
effects that need depth. They appeared in the review, but they need data or
passes that a single 2D preset cannot provide.
