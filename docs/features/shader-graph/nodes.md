---
icon: lucide/boxes
---

# Nodes and presets

Use the palette to find typed operations and **Presets** to start with a complete effect. This reference explains node families, parameters, coordinate systems and edge cases. For exact sockets and example inputs, open a node's book button in the palette or Inspector.

## Find the right node

| I need… | Node family |
| --- | --- |
| Coordinates and image sampling | [UV transforms](#uv-transforms) |
| Effects on one frame of a sprite sheet | [Sprite sheets](#sprite-sheets) |
| Distortion, transparency and outlines | [Pixel effects](#pixel-effects) |
| Simulated depth | [Fake 3D sprites](#fake-3d-sprites) |
| Repeatable tiles and patterns | [Symmetry and tiling](#symmetry-and-tiling), [noise and tiles](#noise-and-tiles) |
| Grain, stripes and dot screens | [Pattern masks](#pattern-masks), [halftone screens](#halftone-screens) |
| Procedural shapes and outlines | [Pixel Perfect masks](#pixel-perfect-masks), [signed distance fields](#signed-distance-fields) |
| Color grading and layering | [Color and Composite nodes](#color-and-composite-nodes) |
| Rotation and complex arithmetic | [Complex numbers](#complex-numbers), [quaternion rotations](#quaternion-rotations) |

## Start from a preset or apply one to a sample

[![The Shader presets dialog with Wave selected and its proposed GLSL](../../assets/shader-graph/graph-presets.png)](../../assets/shader-graph/graph-presets.png)

*Browse and inspect a preset before inserting a draft or replacing the document. Click to see the full-size dialog.*

Choose **Presets** to browse 50 LÖVE templates. Search by name, category,
or control. Try **Wave**, **Outline**, **Hit Flash**, **Water Shimmer**,
**Voronoi Energy**, **CRT Screen**, **Normal Map Light**, or the five **SDF**
shapes. Inspect the GLSL before
applying it. Opening the picker and changing the selection leave the file
untouched. Editing the shader in another view closes the preview.

- **Place draft** puts a pixel preset on the canvas without writing GLSL.
  Edit its defaults and wire its output to a compatible input, such as
  **Fragment Output**. This writes the connected draft in one edit. You
  can also drop a diamond-marked effect from the palette on empty canvas.
- **Apply to Texel** wraps the selected two-input sample, preserving its
  image and UV arguments. Try **Posterize** on the wave example. Dropping
  the effect directly on the Texel card does the same thing. Open the
  resulting call to see the operations inside. An identical earlier
  definition can serve several calls with different values.
- **Replace shader** writes the entire preview in one undoable edit. If
  the document has unsaved edits, confirm the replacement or cancel it.
  The Wave template displaces both axes. Try Strength 0.025, Frequency 28
  and Speed 1.6. Frequency also multiplies elapsed time.
- **Vertex Wave** needs a subdivided mesh. Choose **Preview vertex insertion**
  to inspect the code to append to an existing pixel shader, then **Insert
  vertex stage**. A second position stage is refused. Replacing the whole
  file instead gives you the vertex wave and a pass-through pixel stage.

Insertion needs a complete shader without conditional directives. Conflicting
helper names and shadowed bindings are rejected. Preset arguments and helper
bodies are ordinary GLSL. Opening an existing shader leaves its bytes alone,
even if its original template has changed.

Try `tua build` and `love build --presets` from `examples/features`.
Open `src/assets/preset-layers.glsl` and change the Wave strength on
the reflection from 0.006 to 0.018. Rebuild to compare the waves above
and below the waterline.

### Adjust one instance

Select a preset call and open **Inspector → Preset controls** to change
numbers, vectors and colors for that call. **Sprite** and **Noise texture**
list compatible image inputs. Choose a different image for one instance
without changing other calls. **Reset instance** restores literal values and
the default noise binding in a single undo step. It keeps the sprite, UV,
time and connected expressions. Use **Open ↗** to edit the shared helper.
After customizing its body, edit the call arguments directly.

### Animate and supply textures

Send elapsed seconds to animated shaders. Quaternion UV Rotate, Symmetry
Kaleidoscope and Truchet Tiles use `time`. Checker Flash and Voronoi Energy
are static. Check `shader:hasUniform("time")` when switching presets.

**Texture Noise Water** requires a separate noise image. Set `noiseWidth`
and `spriteWidth` on the call to the corresponding image widths in pixels
(defaults 64 and 65). Bind the image once after loading or reloading the
shader. Update time before drawing.

```lua
shader:send("noiseTexture", noiseImage)
shader:send("time", love.timer.getTime())
```

### Light, blur and screen effects

| Preset | What it does | Good to know |
| --- | --- | --- |
| **Blur** | Softens in both directions | Radius is in screen pixels. It looks best up to about 8. |
| **Directional Blur** | Blurs along Direction | For a wide blur, draw across to a Canvas, then draw that Canvas down. |
| **Bloom** | Makes bright parts glow | Draw it twice and add the result. See [Bloom](#bloom). |
| **CRT Screen** | Curve, scanlines and soft edges | Use it on a Canvas that fills the screen. Lines fade out when they are too thin to draw. |
| **Light Rays** | Streaks from the bright parts | Origin is the point the light comes from. Raise Threshold to use only the brightest parts. |
| **Tilt Shift** | Keeps a band sharp and blurs above and below it | Focus is the height of the sharp band, from 0 at the top to 1 at the bottom. A scene looks like a small model. |
| **Sharpen** | Makes edges crisper | A high Amount draws bright edges around shapes. |
| **Film Grain** | Moving grain, like old film | The grain changes 24 times a second and needs `time`. Size is in screen pixels. |
| **Card Foil** | A shine that sweeps across, like a foil card | Move **Sweep** from 0 to 1. Set **Rainbow** to 0 for gold only. |
| **Four Colors** | Four colors by brightness | Change the four colors for your own handheld look. |
| **Color Blind View** | How a color-blind player sees the picture | **Kind** 0 is red-blind, 1 green-blind and 2 blue-blind. See [Check colors for color-blind players](#check-colors-for-color-blind-players). |
| **Normal Map Light** | Lights the sprite from Light Position | Needs a normal map. |
| **Image Distort** | Moves pixels by a second image | Needs a distortion map. |
| **Image Palette** | Picks colors by brightness | Needs a palette image, dark on the left. |

A preset cannot draw outside the sprite. Leave clear space around it for
**Blur** and **Light Rays**, or use them on a Canvas. **Tilt Shift** and
**Color Blind View** are meant for the whole picture, so use them on a Canvas
that fills the screen.

To move **Sweep** on **Card Foil** from your game, for example with the mouse,
expose it as an extern. See [Expose and manage uniforms](editing.md#expose-and-manage-uniforms).
In the preview, choose **Loop** for it under **Runtime inputs** to watch the shine
cross the sprite.

The last three need a second image. Send it once after loading the shader:

```lua
shader:send("normalTexture", love.graphics.newImage("player_normal.png"))
shader:send("distortTexture", shockwaveCanvas)
shader:send("paletteTexture", love.graphics.newImage("palettes.png"))
```

- **Normal map**: green points up. If your map has green pointing down, set the
  second number of **Bump** to `-1.0`.
- **Distortion map**: red moves left and right, green moves up and down. Half
  red and half green means no movement, and alpha sets how strong it is. You can
  draw shockwaves to a Canvas and send that.
- **Palette**: each row of the image is one palette. **Row** goes from 0 at the
  top to 1 at the bottom. Use nearest filtering to keep hard color steps.

Previews show a sample image until you choose one. See
[Test runtime inputs](workspace.md#test-runtime-inputs).

### Bloom

**Bloom** works on the whole picture, so draw your game to a Canvas first. Then
draw with the shader twice and add the result. The first draw keeps the bright
parts and blurs across, and the second blurs down. Tell the shader which draw
it is with `passDirection`:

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

Call `drawBloom` from `love.draw`. `drawGame` is your own drawing code, and
`shader` is the loaded shader. Create the Canvases once, and again when the
window changes size. If your game uses stencils, set the first Canvas with
`{ scene, stencil = true }`.

| Input | What it does |
| --- | --- |
| **Threshold** | How bright a part must be to glow. Lower it for more glow. |
| **Radius** | The blur in Canvas pixels. At half size, 8 is 16 pixels on screen. |
| **Strength** | How strong the glow is. |

Faint lines can show around thin shapes when Radius is much above 8. For a wider
glow, use smaller Canvases instead: divide by 4, and draw with 0.25 and 4.

The preview makes both draws and shows the finished glow. Use **Passes** above
the picture to look at the first or second draw alone. Turn on **Range check**
to see in orange where the glow is too bright for the screen.

**Copy as Lua** in **Runtime inputs** copies this Canvas code, after the
`shader:send` calls for any other inputs. From `examples/features`, run
`tua build` and `love build --bloom` to see it in a small scene.

### Check colors for color-blind players

About one man in twelve sees fewer colors than most people. Draw your game
to a Canvas, then draw that Canvas with **Color Blind View**. If two things
that should look different now look the same, change one of their colors or
add a shape or pattern.

| Kind | Who sees it this way |
| --- | --- |
| 0 | Red-blind (protanopia) |
| 1 | Green-blind (deuteranopia), the most common |
| 2 | Blue-blind (tritanopia), which is rare |

**Strength** below 1 mixes in the original colors. The view is a close guess,
based on Machado, Oliveira and Fernandes (2009). It is for checking your
colors, not a setting for players.

## Built-in operations and extern inputs

In the compact view, **Sine** and **Cosine** each have an **Angle** input.
**Mix** has **A**, **B**, and **Factor**. **Texel** takes an image and UV
coordinates and returns a color. A number passed directly to a built-in
is editable on that port. A connected expression keeps its wire.

Try replacing `sin(uv.y * 20.0 + time)` in the wave example with
`mix(sin(0.5), cos(time), 0.3)`. Change the angle on **Sine**, then drag the
output of **Extern · time** onto **Angle**. Both operations now read from
one `extern number time;` declaration. The card shows the declared type.
The game still supplies the runtime value.

A float or number uniform can replace a compatible float literal when it is
in scope. An operation such as `sin(0.5)` can share its result through a
local constant when all its arguments are float literals. Tua keeps calls
that depend on runtime values in place. Use **Syntax** to inspect the source
tree, including declaration details and individual arguments.

## UV transforms

Drop **Rotate UV** on the wire entering **Sample Texture → UV**. Its angle
is in radians around the center of the texture. **Twirl UV** fades that
rotation to zero at radius 0.5. **Zoom UV** scales the distance from the
center, so 0.5 gives a twofold zoom. **Flip UV** exposes separate X, Y and
XY results. **Polar Coordinates** returns twice the radius and the angle in
turns shifted by 0.5. At the center it returns (0, 0.5).

**Tiling And Offset** multiplies before adding the offset. The sampler's wrap
mode determines what happens outside the unit square. These pixel nodes use
the effect's texture coordinates until you connect a different vec2.

### Sprite sheets

When you draw one frame of a sheet, the texture coordinates cover only that
part of the image. **Vignette**, **Twirl UV** and other effects that use the
center would then use the center of the whole sheet. Two nodes fix that:

- **Sprite UV** turns sheet coordinates into 0–1 coordinates for the frame.
- **Sheet UV** turns them back, so you can sample the image. It stops at the
  frame's edges, and **Mask** is 0 outside the frame.

For a swirl, connect **Sprite UV → Twirl UV → Sheet UV → Sample Texture**.
For a vignette, connect **Sprite UV** to the **UV** input of **Vignette**.

Both nodes need the same **Quad**: x, y, width and height from 0 to 1. Choose
**Controls → + Parameter → Sprite quad** to add `spriteQuad`, and wire it to
both. Send it before each draw:

```lua
local x, y, w, h = quad:getViewport()
local sheetW, sheetH = quad:getTextureDimensions()
shader:send("spriteQuad", { x / sheetW, y / sheetH, w / sheetW, h / sheetH })
love.graphics.draw(sheet, quad, 100, 100)
```

Until you send a quad, both nodes use the whole image. In the **Preview** tab,
set **Scene → Quad** to a frame in pixels, and `spriteQuad` follows it. Leave a
pixel or more between frames when you use linear filtering, or the edge can
pick up color from the next frame.

From `examples/features`, run `tua build` and `love build --sheet` to see it on
an animated sprite.

Presets read the texture coordinates directly, so on a sheet use the nodes
instead, or draw the frame to a Canvas first.

## Pixel effects

**Texture Strength** scales RGB and raises alpha to the supplied Power plus
one. **Opacity** changes only alpha. **Hit Flash** and **Vignette** keep
alpha. **Dissolve** uses Cut and Soft to reveal a noise pattern with a colored
edge. Unwired Color inputs sample the sprite at the effect's original UV.

**Centered UV** gives both the signed offset and its length. **Fresnel / Rim
2D** makes a radial mask. **Pixelate** uses the render target dimensions on
each axis. **Sprite Outline** samples eight neighbors at a screen-pixel
distance using UV derivatives. **Chromatic Aberration** shifts red and blue
in opposite directions around the offset center. The generated sprite
argument follows the Image parameter even when you rename it.

Connect a time uniform to **Wave Distort** or **Water Displace** for motion.
**Masked Water** keeps the original color if either alpha falls below Mask.
For a separate noise image, wire **Water Noise UV** to **Sample Texture**,
connect an Image extern to Texture and send its RGBA to **Water Displace V2
→ Noise**. Feed the resulting UV into the sprite sampler. Changing Noise W
or Sprite W changes the repeat rate.

### Build your own screen and light effects

Four nodes are the parts of the **CRT Screen**, **Normal Map Light** and
**Image Distort** presets. Use them to change one part, or to mix them with
other nodes.

| Node | What it does | How to connect it |
| --- | --- | --- |
| **Curved UV** | Bends coordinates like an old television. **Mask** is 0 outside the curved screen. | Connect **UV** to **Sample Texture → UV**, and multiply the result's alpha by **Mask**. |
| **Scanlines** | Darkens thin lines across the picture. They fade out when they are too thin to draw. | Connect a color to **Color**. Use the same UV as the picture. |
| **Normal Light** | Lights a color with one light, using a normal map's color. | Sample the normal map with **Sample Texture** and connect it to **Normal**. |
| **Distortion UV** | Moves coordinates by a distortion map's red and green. | Sample the map and connect it to **Push**. Half red and half green means no movement. |

For a whole CRT screen, connect **Curved UV → Sample Texture → Scanlines**.
The [second images](#light-blur-and-screen-effects) work the same way as in the
presets. Send them from your game with `shader:send`.

## Fake 3D sprites

![Billboard projection of the player sprite sheet on a transparent background](../../assets/shader-graph/billboard.png){ width="320" }

From `examples/features`, run `tua build` and `love build --billboard`.
Open `src/assets/billboard.glsl`, change **Billboard UV → Perspective**
from 0.65 to 0.0 and rebuild after saving to remove the perspective effect.

Connect **Billboard UV** to **Sprite Texture Sample** using both UV and Mask.
The sampler clamps the coordinates and multiplies alpha by Mask. Connect
the billboard's Depth to **Fake Depth Shade** for lighting from screen-space
depth derivatives, or to **Billboard Shadow** to vary its offset. Shadow
returns straight RGBA and a separate soft mask. **Parallax UV** exposes
both the displacement and the shifted coordinate.

**Atlas Slice UV** indexes from zero across each row. Its Mask tests local
coordinates before clamping. Depth runs from zero to one across the grid.
**Stacked Sprite Sample** uses the first 1–16 available cells, composites
front to back, and returns straight RGBA, an alpha threshold mask and the
maximum alpha-weighted layer depth. Connect an Image extern to Atlas to
sample a different sheet from the drawn sprite. Use nearest filtering or
padded tiles to avoid linear filtering across cell boundaries.

## Complex numbers

Use vec2 for (real, imaginary). **Complex Conjugate** flips the imaginary
sign. **Complex Multiply** by (0, 1) rotates by a quarter turn. **Complex
Reciprocal** and **Complex Divide** floor the squared denominator at
0.000001, so a zero denominator yields (0, 0).

**Complex Exp**, **Complex Log** and **Complex Power** use radians and the
principal phase. At zero, Log uses a magnitude of 0.001 and a phase of zero.
Power returns one for a zero exponent and zero for a zero base with a
nonzero exponent. Exponential magnitudes use a bounded exponent to keep
large results finite.

## Quaternion rotations

A quaternion is a vec4 in (x, y, z, w) order. Connect **Quaternion From
Angle Axis** to **Quaternion Rotate Vector → Q** to rotate a vec3. A
positive 90° rotation about Z maps X to Y. **Quaternion From Euler**
applies Z, then X, then Y in degrees. **Quaternion Multiply** applies Q
first, then P. **Quaternion Inverse** undoes a unit rotation.

**Quaternion To Angle Axis** gives separate degree and vec3 outputs.
**Quaternion From To Rotation** chooses a perpendicular axis for opposite
directions. Zero directions use X, a missing rotation axis uses Z and a
zero quaternion falls back to identity. **Quaternion Slerp** takes the
shorter arc and clamps T to 0–1.

## Symmetry and tiling

**Reflection Symmetry** folds UVs along a line through Position. Direction
runs along the line and Glide shifts the reflected half. **Rotation Symmetry**
repeats a sector around Position. Angle Rad sets its start and Order sets
the number of copies. Both nodes default to the center of the sprite.

**Tiling Symmetry** uses mode 0 for square rows, 1 for hexagons, 2 for
triangles and 3 for herringbone. Cell Size controls spacing. Offset shifts
each successive square row. Wire **Tile UV** into a texture sample for the
local coordinate around (0.5, 0.5), **Cell Index** into a seed for a stable
value per tile, or **Cell Pos** into a calculation that uses the tile center.
Tile UV retains the scale of the original UVs.

## Seeded random values

Connect **Tiling Symmetry → Cell Index** to Seed for a repeatable value
per cell. A constant vec2 gives the same result across the draw. The hash
uses floating-point trigonometry, so identical seeds can differ across
graphics drivers.

**Random Integer Range** produces a float with an integer value from
ceil(Min) up to, but excluding, ceil(Max). An empty range returns ceil(Min).
**Random Circle** and **Random Sphere** sample the interior in mode 0 and
the boundary in mode 1. **Random Rotation** returns a unit quaternion.
**Random Color** produces RGB and HSV from one sample. Hue wraps around
one, so Min HSV (0.9, 0.5, 0.8) and Max HSV (0.1, 1, 1) span red.

## Noise and tiles

These pixel nodes use the effect's texture coordinates until you connect
a different vec2. **Simple Noise** hashes the coordinates into fine grain.
**Gradient Noise** smoothly interpolates lattice values. **FBM Noise**
combines four octaves, doubling frequency and halving weight at each step.
**Voronoi Cells** measures distance to the nearest neighboring site.
Increase **Scale** for smaller features. **Checkerboard** averages across
the pixel footprint when checks get small.

**Ripple** moves U by a sine of V. Connect an extern to Time to animate it.
**Truchet Tiles** uses Position plus Time × Scroll. Tile Mode 0 makes
squares, 1 makes triangles and 2 makes hexagons. Size is the cell scale
in UV units. Seed controls the layout, Rotate and Reflect enable random
orientations, and Width sets the arc half-width. The three outputs share
one calculation. Use **Tile UV** to sample a texture, **Index** to choose
a variant from zero through Variants minus one (1–16 variants), or **Mask**
to blend along the arcs. Choose the Noise node for these sockets and the
Pattern preset to replace a whole shader.

## Pattern masks

**Zig Zag**, **Sine Waves** and **Round Waves** repeat along U. Wavelength
sets the horizontal period. Amplitude controls the vertical excursion.
Round Waves caps each arc at a semicircle. **Dots** takes horizontal and
vertical spacing, a horizontal offset per row and a radius. These masks
use UV units and pixel derivatives to soften edges.

**Spiral** and **Whirl** wind around the origin. Connect the first output
of **Centered UV** to move the origin to the middle of the sprite. Widths
sets the bright and dark band sizes in that order. Use UV units for waves
and Spiral, degrees for Whirl. The Whirl input adds degrees of rotation
per unit of radius. Try widths `20 40` and Whirl `-120` for six curved arms.

## Halftone screens

Insert **Halftone Mono** on a float wire, or place **Halftone Color** on
the RGBA wire from **Texel** to the fragment output. Color screens red,
green and blue separately and keeps alpha. Mode 0 uses circles, 1 blends
between dark and light dots, and 2 uses squares. Offset is the direction
and spacing of the grid in UV units. For example, `0.02 0` places 50 dots
across the texture at Scale 1. Increase Scale for finer dots. To line up
all three screens, give Offset R, G and B the same vector.

A zero offset or nonpositive scale passes the input level through. When
the spacing falls below one pixel, the screen fades to the input level
to limit flicker.

## Pixel Perfect masks

These pixel-stage nodes return 1 on the mark and 0 elsewhere. They use
the local UV change across a screen pixel, so zooming in keeps the marks
one pixel thick. Connect a mask to **Mix → T** to switch between two scalar values.

- **Pixel Point** marks the pixel containing Position. **Pixel Point Grid**
  repeats it in both directions. Width sets spacing in UV units.
- **Pixel Ray** draws through Position in both directions. A zero Direction
  leaves the mask empty. **Pixel Line** stops at A and B. Equal endpoints
  give a point. **Pixel Rays** and **Pixel Lines** repeat perpendicular to
  their direction, with Width setting the distance between copies.
- **Pixel Circle** and **Pixel Polygon** draw outlines. Polygon Radius
  measures from Center to a side. Angle rotates the polygon in degrees.
  Sides rounds to a whole number with a minimum of three.

The default UV is the effect's third parameter. A non-square texture
stretches a UV circle. Scale the coordinates about the center to compensate.

## Signed distance fields

A **signed distance field** (SDF) is a float. It is negative inside a shape,
zero on its edge and positive outside. Start with **SDF Circle**, connect
its SDF output to **SDF Sample** and use the resulting Mask to blend values.
The shapes use the effect UV by default.

**SDF Line** is a vertical band centered on Position with the specified
full Width. **SDF Rectangle** also uses full Width and Height. For **SDF
Polygon**, Radius measures to a side. Rectangle and Polygon expand the
shape outward by Corner R and round its corners.

**SDF Sample** fills the shape. A positive Offset expands the fill.
**SDF Sample Strip** covers the distances between Min and Max. Try
`-0.01` and `0.01` for a stroke centered on the edge. Equal or reversed
limits give an empty mask. Both samplers estimate coverage across a screen
pixel, including narrow strips between sample centers.

## Combining distance fields

Connect two signed distances to **SDF Boolean** or **SDF Soft Boolean**.
**Union** includes either shape, **Intersect** keeps their overlap and
**Diff A-B** cuts B out of A. These outputs are still distances. Connect
them to **SDF Sample** for a fill or **SDF Sample Strip** for an outline.
Reusing several outputs shares one call.

Soft Boolean rounds the join within the Smooth distance. Zero or negative
Smooth gives the exact hard result. Swap A and B to reverse the cut.

## Color and Composite nodes

![Hue-shifted sprite sheet with alpha preserved](../../assets/shader-graph/color-layers.png){ width="320" }

Run `tua build` and `love build --colors` from `examples/features`. Open
`src/assets/color-layers.glsl` and set **Effect Mix → Opacity** to `1.0`.
The left edge keeps the original color and the right edge gets the full
hue rotation. Save and rebuild to see the change in LÖVE.

**Color** includes Desaturate, Hue Shift (turns), Invert Color, Contrast,
Posterize, Brightness and Gamma Correct. They keep alpha. Multiply Color
multiplies all four channels. Blend Add saturates all four, while Blend Screen
and Blend Overlay use the greater alpha. Try dropping **Invert Color** onto
a texture wire, then set **Amount** to `0.5` for neutral gray. Choose the node
under **Color** for an operation, or the diamond under effects for a preset.

**Lab Convert** takes linear RGB (`0`), CIE Lab (`1`) or LCh (`2`) for
**From** and **To**. The white point is D65. LCh stores hue in radians.
Keep Lab and LCh values in floating-point wires until conversion back to
RGB. **Lab Complementary** flips both chromatic axes. **Lab Split Scheme**
rotates hue in both directions by the supplied angle in degrees. **Lab Dual
Scheme** returns the positive rotation, the opposite color and the rotated
opposite. Each output retains the original alpha.

**Composite** treats A as the foreground and B as the background, both
straight RGBA. Mode rounds to Over (`0`), In (`1`), Out (`2`), Atop (`3`)
or XOR (`4`). **Effect Mix** interpolates all channels by mask × opacity.
**Blend Modes** also weights by layer alpha. Choose Normal, Multiply, Screen,
Overlay, Add or Difference from its outputs.

- **Alpha Mask** returns coverage and an RGBA result with scaled alpha.
  **Color Key Mask** uses RGB distance and scales all four channels.
  **Luma Mask** measures linear luminance. **Mask Range** accepts reversed
  limits. Set **Invert** to `1` to reverse a mask.
- **Mask Combine** exposes Multiply, Add, Max, Min and Subtract. Each
  input and output stays in the range 0–1.
- **Gradient Map** interpolates two colors. **Color Ramp** adds a middle
  stop and an adjustable midpoint. Both interpolate alpha too.
- **Palette Swap** matches up to three source colors. Increase **Pairs**
  to enable B and C. Overlapping matches blend by weight. **Mask** shows
  the matched coverage before **Strength**.

## Color tiles example

![Repeating tiles with seeded colors and rotated sprites](../../assets/shader-graph/color-tiles.png){ width="320" }

From `examples/features`, run `tua build` and `love build --tiles`. Open
`src/assets/color-tiles.glsl` in Shader Graph. **Tiling Symmetry** sends
its cell index to **Random Color** and local coordinates through **Complex
Multiply** to scale the sprite. Change **Quaternion From Angle Axis → Angle
Deg** from 15 to 45 and rebuild after saving. The sprites rotate inside
their cells while each background keeps its original color.

## Eclipse example

Run `tua build` and `love build --eclipse` from `examples/features`. Open
`src/assets/eclipse.glsl` in Shader Graph. Follow the sun and moon into
**SDF Boolean**. Its **Diff A-B** output feeds **SDF Sample** to draw
the crescent. **Union** feeds **SDF Sample Strip** to outline the pair.
Change the moon's **SDF Circle → Radius** from 0.268 to 0.18, save and
rebuild. The moon now fits inside the sun, leaving a bright ring. The
satellite still follows the one-pixel orbit drawn by **Pixel Circle**.

## Screen-print example

Run `tua build` and `love build --print` from `examples/features`. In
`src/assets/screen-print.glsl`, **Gradient Noise** shapes the ridge and
**Ripple** moves the **Sine Waves** mask across the water. Stop the motion
by setting Amp to zero. Double **Halftone Color → Scale** from 0.75 to
1.5 to halve the dot spacing. Save the shader and rebuild to see the
change in the running demo through ShaderScan.
