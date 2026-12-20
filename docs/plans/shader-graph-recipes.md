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
| R3 | Needs a short design | Bloom with its Canvas code |
| R4 | Later | Smaller presets, and nodes made from the R1 presets |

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

- [ ] Suggest `love_ScreenSize` only when an extern clearly holds the screen
  size.

## R3 · Bloom

A good bloom draws to a Canvas several times: keep the bright parts, blur
across, blur down, then add the result to the picture.

- [ ] Design first. Previews draw one pass, and several passes are out of scope
  in the [preview plan](shader-graph-preview.md#out-of-scope).
- [ ] A useful first step is **Copy as Lua** that includes the Canvas code for
  **Directional Blur**.
- [ ] Decide whether the preview shows one pass, or the finished result.

## R4 · Later

- [ ] **Card Foil**: a gold or rainbow sweep that follows an input.
- [ ] **Film Grain**, **Tilt Shift** and **Sharpen**.
- [ ] Filters that show what a color-blind player sees.
- [ ] Nodes for the reusable parts of the R1 presets: curved UV, scanlines,
  normal map light and image distortion. Nodes join the
  [authoring inventory](../../editors/vscode/test/shader-graph-inventory.csv)
  only if its checks need them.

## Not planned

Full 3D lighting, shadow maps, image upscalers such as 4xBR, and screen-space
effects that need depth. They appeared in the review, but they need data or
passes that a single 2D preset cannot provide.
