---
icon: lucide/aperture
---

# Pixel view, tilt-shift and depth of field

A camera can draw its scene at a low resolution with sharp square pixels. It
can blur the top and bottom of the view like a miniature photo, and blur by
distance from a focus point like a real lens. All three are camera settings.
Set them, then call `world:draw(camera, "solid")` as usual. Anything you draw
after the scene, such as the HUD, stays at full resolution.

| Full resolution | Pixel view, 180 lines |
| --- | --- |
| ![The island at full resolution](../../assets/experimental-3d/lens/lens-full-resolution.png) | ![The island in a 180-line pixel view](../../assets/experimental-3d/lens/lens-pixel-view.png) |

| Pixel view with tilt-shift | Depth of field on the hiker |
| --- | --- |
| ![Tilt-shift keeps a band across the middle sharp](../../assets/experimental-3d/lens/lens-tilt-shift.png) | ![Depth of field keeps the hiker sharp](../../assets/experimental-3d/lens/lens-depth-of-field.png) |

| I want to… | Call | Check |
| --- | --- | --- |
| Draw chunky pixels and keep the HUD sharp | [`camera:setResolution(180)`](#draw-the-scene-with-large-pixels) | Every scene pixel is the same square block. |
| Make the world look like a miniature model | [`camera:setTiltShift(settings)`](#blur-above-and-below-a-band) | A band across the view stays sharp. |
| Keep the player sharp and soften the rest | [`camera:setDepthOfField(settings)`](#blur-by-distance) | The sharp depth follows the player while the camera moves. |

## Try the island

From the Tua checkout, run `cd examples/3d/scene3d-island`, then `tua dev`.
A hiker stands on the beach in a pixel view with tilt-shift. Walk them around
the island, onto the dock, and between the trees and the cabin. They can
jump, glide, climb and swim, and each piece of sea glass they find adds
climbing stamina. The keeper on the dock can lend them a boat to drive
around the island. The camera follows and turns around them. Depth of field
and the tilt-shift band stay on the hiker.

| Keyboard | Gamepad | Action |
| --- | --- | --- |
| Arrows or WASD | D-pad or left stick | Walk or swim. Keep pushing into a steep face to climb it |
| Space | Bottom face button | Jump. Hold while falling to glide |
| **Enter** | Bottom face button | Talk to the keeper, board the boat, or step off it |
| Arrows, aboard | D-pad, aboard | Open and close the throttle, and steer |
| **X**, aboard | Left face button, aboard | Turn the engine off or on |
| **Q**, **E** | L2, R2 | Turn the camera around the hiker |
| **Q** + **E** + arrows | L2 + R2 + D-pad | Tilt the camera up toward a top view or down toward the water, or turn it |
| **P** | Lens page | Cycle the pixel view: an eighth, a sixth, a quarter, a third and half of the window height, then full resolution |
| **T** | Lens page | Turn tilt-shift on or off |
| **F** | Lens page | Turn depth of field on or off |
| **[**, **]** | Lens page | Keep less or more of the view in focus |
| **L** | Light page | Switch the [lighting profile](surfaces.md#choose-shadow-quality) |
| **1** to **4** | Light page | Change one shadow setting: on or off, map size, edges, or the hiker's shadow |
| Shift + arrows | Light page | Move the sun around the island or up and down |
| Wheel | View page | Zoom |
| **Tab** | View page | Hide or show the HUD during play |
| **Page Up**, **Page Down** | L1, R1 | Turn between play and the Lens, Light, Sea, Terrain and View pages |
| **Esc** | Menu, or L1 + Select | Quit |
| Click | — | Focus on the clicked point |
| **H** | — | Focus on the hiker again |
| Drag | — | Orbit and tilt the camera |

On a settings page, the D-pad picks a setting with up and down and changes it
with left and right. The bottom face button selects it, and the right one goes
back to play. Start opens the last page used, or goes back to play. The Sea page
changes the wind, turns the swells on or off and changes the
[shore water](surfaces.md#change-the-shore-while-the-game-runs). The Terrain page
[terraces the ground](surfaces.md#choose-how-hard-the-terrain-steps) while you play.

In a 720-pixel window, the pixel view uses 90, 120, 180, 240 and 360 lines.
On a 640×480 handheld it uses 60, 80, 120, 160 and 240. Each height divides
the window evenly, so every scene pixel is a square block of the same size.
Face buttons go by position because controllers label them differently.

The focus setting has five steps from Narrowest to Widest. Each step scales
the tilt-shift band `width` and the depth of field `range` together, so both
effects keep the same amount of the view sharp. The island's `src/lens.tua`
keeps the steps in a table.

With depth of field on, click the dock, the peak and then the cabin. The focus
eases toward each point, like a camera operator pulling focus:

![Focus moves from the dock to the peak and then to the cabin](../../assets/experimental-3d/lens/lens-focus-pull.gif)

The island is built from flat-colored triangles in `src/lowpoly.tua`, lit by
the daylight sun with a four-step toon ramp. The hiker in `src/hiker.tua` is
a Scene3D character capsule; see
[Jump, glide, climb and swim](movement.md#jump-glide-climb-and-swim) for how
it reads its contacts. Hidden boxes block the cabin, the trees and the rocks.
`src/seaglass.tua` places the sea glass, `src/lens.tua` holds the lens settings, `src/sunlight.tua` moves the sun,
`src/lighting.tua` holds the lighting profiles, `src/hud.tua` draws the HUD,
and `src/main.tua` handles input and the camera.

## Draw the scene with large pixels

```tua
camera:setResolution(180)
```

The camera renders its solid draw 180 pixels tall. The width follows the
viewport's aspect ratio. The scene is then stretched to the viewport with
nearest sampling, so its pixels stay square and sharp. Pass `nil` to draw at
full resolution again.

Pick a height that divides the window height evenly. A 720-pixel window shows
90, 120, 180, 240 or 360 lines as 8×8, 6×6, 4×4, 3×3 or 2×2 blocks. Other
heights give blocks of mixed sizes.

Only the scene is low resolution:

- `camera:screenRay`, `camera:project` and the viewport still use logical
  window pixels, so picking and screen labels work unchanged.
- Text and shapes drawn after `world:draw` stay sharp.
- Material dithering (`ditherLevels`) and the fog visibility pattern work in
  scene pixels, so their patterns grow with the pixels.
- The world's `msaa` option still applies to the small scene. Use 0, the
  default, for hard pixel edges.

When the camera moves, edges shift by whole scene pixels. This crawl is part of
the low-resolution look.

## Blur above and below a band

Tilt-shift keeps a horizontal band of the view sharp and blurs above and below
it. Combined with a high camera and a narrow field of view, the scene looks like
a small model. The island starts with a 32° vertical field of view and an
orbit distance of 28 units. Use the mouse wheel to zoom.

```tua
camera:setTiltShift({
  center = 0.55,
  width = 0.3,
  falloff = 0.35,
  blur = 0.006,
})
```

| Field | Meaning | Default |
| --- | --- | --- |
| `center` | Middle of the sharp band, from 0 at the viewport top to 1 at its bottom | 0.5 |
| `width` | Height of the sharp band, as a share of the viewport height | 0.2 |
| `falloff` | Distance beyond the band over which blur grows to full, as a share of the viewport height | 0.3 |
| `blur` | Largest blur radius, as a share of the viewport height, up to 0.05 | 0.01 |
| `angle` | Band rotation in radians | 0 |

Blur sizes are shares of the viewport height, so the same settings look alike
at any window size and in the pixel view. A `blur` of 0.006 is about one scene
pixel at 180 lines and about four window pixels at 720. To keep a clicked object
sharp, set `center` to the click's Y position divided by the viewport height.
Pass `nil` to turn tilt-shift off.

## Blur by distance

Depth of field keeps a range of distances sharp and blurs what lies in front
of and beyond it. Distances run along the view direction in world units, the
same depth that `camera:project(point).depth` returns. To keep the player
sharp, measure the player's depth every frame:

```tua
local depth = camera:project(player.position).depth
camera:setDepthOfField({
  focus = depth,
  range = 4,
  falloff = 12,
  blur = 0.01,
})
```

| Field | Meaning | Default |
| --- | --- | --- |
| `focus` | Sharpest distance from the camera | Required |
| `range` | Depth around the focus that stays fully sharp | 0 |
| `falloff` | Distance beyond the sharp range over which blur grows to full | The focus distance, or 1 if that is smaller |
| `blur` | Largest blur radius, as a share of the viewport height, up to 0.05 | 0.01 |
| `near` | Blur surfaces in front of the sharp range | `true` |

A blurred object in front of the focus spreads over the sharp scene behind it,
as it would through a real lens. Set `near = false` to blur only the
background. Pixels with no scene geometry count as infinitely far away, so a sky
drawn inside the scene, with the [background callback](rendering.md#draw-a-sky-through-gaps-in-opaque-geometry),
blurs with the far distance. A sky drawn before `world:draw` stays as you drew
it.

The setter copies its settings, so you can reuse one table and change its
fields between calls. To pull focus smoothly, ease the distance toward its new
value each frame. The island example does this:

```tua
local wanted = camera:project(focusPoint).depth
focusDepth = focusDepth + (wanted - focusDepth) * (1 - math.exp(-5 * dt))
```

To focus where the player clicks, cast `camera:screenRay(x, y)` with
`world:raycast` and focus on the hit point. Pass `nil` to turn depth of field
off.

## Use the settings together

The pixel view, tilt-shift and depth of field combine. Where both effects blur
a pixel, it takes the larger blur. In the pixel view the blur is computed per
scene pixel, so blurred areas keep the same square blocks.

The lens applies when `world:draw(camera, "solid")` composites the scene onto
the current canvas or window. That includes a draw inside an
[effect stack](cameras.md#animate-the-lens-and-stack-screen-effects): the stack's
shaders run on the finished lens image. A direct draw into your own canvas,
`world:draw(camera, "solid", submit, canvas)`, ignores the lens, because that
canvas's size and contents belong to you.

## Costs and limits

- Each camera with a lens setting keeps its own canvases: the scene at the
  chosen resolution, four blur canvases when tilt-shift or depth of field is
  on, and a depth canvas for depth of field. Turning all three settings off
  releases them.
- The blur pass targets a radius of eight pixels or less. For larger blurs
  it halves each dimension until it reaches that target or one sixteenth of
  the scene resolution. At that limit the radius can exceed eight pixels.
  Each pixel takes 12, 24 or 48 samples depending on the radius.
- Depth of field reads the scene's depth. LÖVE 11 cannot read a multisampled
  depth buffer, so the scene renders without multisampling while depth of
  field is on.
- Tilt-shift and depth of field need a GPU that can draw to two canvases at
  once, and depth of field needs a readable depth format. Desktop OpenGL 3 and
  OpenGL ES 3 have both. Without them, the scene draws sharp.

The lens checks pass on an Apple M3 Max and on an RG35XX Plus handheld with a
Mali-G31 GPU under OpenGL ES 3.2. Frame times for the island, with the hiker
in focus:

| Mode | Apple M3 Max, 1280×720 | RG35XX Plus, 640×480 |
| --- | --- | --- |
| Full resolution | 1.6–1.9 ms | 21 ms |
| Pixel view, 240 lines | 1.7 ms | 16.7 ms |
| Pixel view with tilt-shift and depth of field | 1.7–2.7 ms | 16.7 ms |
| Full resolution with tilt-shift | 1.7–1.8 ms | 48 ms |
| Full resolution with depth of field | 1.8–1.9 ms | 71 ms |

Each value is the mean of 180 or 300 timed frames with vsync requested off. On
the Mac, the range covers three passes, and the differences between modes were
within the variation between passes. The handheld still presented at 60 Hz,
so its values step in whole display frames of 16.7 ms. On a small GPU, pair
tilt-shift and depth of field with the pixel view. The blur then covers far
fewer pixels, and the island kept 60 frames per second.

The blur follows the design in Jasper Flick's
[Depth of Field](https://catlikecoding.com/unity/tutorials/advanced-rendering/depth-of-field/)
tutorial at Catlike Coding. Each pixel has a signed circle of confusion, a disc
of samples is split into background and foreground, and the result is blended
with the sharp image.

[Method signatures](reference.md#scenecamera) · [Option fields](records/rendering.md#scenetiltshift)
