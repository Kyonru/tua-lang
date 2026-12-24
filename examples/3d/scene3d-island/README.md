# Scene3D island

A small low-poly island seen through a miniature lens. Walk a hiker across
the beach, along the trail and out onto the dock, past pines, round trees,
rocks and a cabin under a snowy peak. The hiker jumps, glides on a leaf,
climbs steep faces until their stamina runs out, and swims. Five pieces of
sea glass lie around the island, and each one found adds a pip of stamina:
enough, with one piece, to climb the crag to the summit. The keeper on the
dock talks through a Tua dialogue script and can lend the hiker a motorboat
to drive around the island. Swells roll across the sea with the wind, so
the waterline climbs the beach and falls back unevenly, and a swimmer or the
boat rides them. Wave caps drift with them, foam rings the sand, the dock
posts and the rocks, and the boat leaves a foam wake.
Everything is built in code from flat-colored triangles. The scene shows the Scene3D
[pixel view, tilt-shift and depth of field](../../../docs/features/experimental-3d/lens.md),
and it plays with a keyboard and mouse or a gamepad, including on a handheld.

![The island in a pixel view with tilt-shift](../../../docs/assets/experimental-3d/lens/lens-tilt-shift.png)

## Run

From this directory, use a Tua build with Scene3D and LÖVE 11:

```sh
tua build
love build
```

When using a Tua compiler built in this checkout, run
`../../../target/debug/tua build` for the first command.

| Keyboard | Gamepad | Action |
| --- | --- | --- |
| Arrows or WASD | D-pad or left stick | Walk or swim. Keep pushing into a steep face to climb it |
| Space | Bottom face button | Jump. Hold while falling to glide |
| Enter | Bottom face button | Talk to the keeper, board the boat, or step off it |
| Up, Down, aboard | D-pad, aboard | Open and close the throttle; down goes astern |
| Left, Right, aboard | D-pad, aboard | Steer the boat |
| X, aboard | Left face button, aboard | Turn the engine off or on |
| Q, E | L2, R2 | Turn the camera around the hiker |
| Q + E + arrows | L2 + R2 + D-pad | Tilt the camera up toward a top view or down toward the water, or turn it |
| Page Up, Page Down | L1, R1 | Turn between play and the settings pages |
| — | Start | Open the last settings page, or go back to play |
| Esc | Menu, or L1 + Select | Quit |
| Click | — | Focus on the clicked point |
| H | — | Focus on the hiker again |
| Drag | — | Orbit and tilt the camera |

The settings pages group the settings by what they change. On a page, the
D-pad or arrows pick a setting with up and down and change it with left and
right, and the bottom face button or Enter selects it. The right face button
or Backspace goes back to play. L2 and R2 still turn the camera. With the
keyboard, the lens, light and view settings also have their own keys:

| Page | Setting | Key | Choices |
| --- | --- | --- | --- |
| Lens | Pixel view | P | An eighth, a sixth, a quarter, a third or half of the window height, or full resolution |
| Lens | Tilt-shift | T | On or off |
| Lens | Depth of field | F | On or off |
| Lens | In focus | [, ] | Five steps from Narrowest to Widest |
| Light | Profile | L | Dynamic, Static, Handheld or No shadows |
| Light | Shadows | 1 | On or off |
| Light | Map size | 2 | 512, 1024 or 2048 pixels |
| Light | Edges | 3 | Soft or hard |
| Light | Hiker shadow | 4 | A cast shadow or a disc |
| Light | Sun direction, Sun height | Shift + arrows | Hold to move the sun around the island or up and down |
| Sea | Swells | — | On, or off for the flat surface that only washes up and down the shore |
| Sea | Wind | — | Calm, or up to 2.5 units per second. Stronger wind raises higher swells |
| Sea | Wind direction | — | Hold to turn the wind, and the swells with it |
| Sea | Swell height, length, period | — | Height at full wind, distance between crests, and seconds between crests |
| Sea | Shore wash | — | How far the whole sea washes up and down the beach |
| Sea | Foam band | — | How deep the foam along the shore reaches |
| Sea | Clear depth | — | How deep the water gets before it shows its full color |
| Terrain | Terraces | — | Painted in LDtk, Even, or Off for the painted slopes |
| Terrain | Step | — | Height between shelves, from 0.4 to 3 units |
| Terrain | Ramp hardness | — | How the ramps join shelves, from 0, the painted slope, to 1, flat shelves joined by walls. Even terraces have ramps everywhere |
| Terrain | Paint | — | By pixel, or by facet for the trail colored a whole triangle at a time |
| View | Distance | Mouse wheel | Hold to zoom |
| View | Camera height | Q + E + arrows | Hold to tilt the camera |
| View | HUD in play | Tab | Shown or hidden. Settings pages always show |
| View | Quit | Esc | Select to quit |

The light page also shows the frame time and how many shadow passes the world
draws each second.

Face buttons go by position because controllers label them differently. The
pixel view uses an eighth, a sixth, a quarter, a third or half of the window
height, so its blocks stay square: 90, 120, 180, 240 and 360 lines at 720
pixels, or 60, 80, 120, 160 and 240 on a 640×480 handheld. The focus setting
scales the tilt-shift band and the depth of field range together, in five
steps from Narrowest to Widest. The hint strip shows the controls for the
device in use. During play with the keyboard, the lens and light settings
stay on screen with their keys; with a gamepad, play shows only the page
tabs, the frame time and the hints.

## The keeper and the boat

`src/keeper.tdialogue` holds the keeper's lines and replies, and
`src/talk.tua` plays them with the `Dialogue` builtin. The first talk
offers the boat, with replies to take it, ask how it handles, or decline.
Later talks start at the named entry points `offer` and `again`. The game
lends the boat when the conversation reaches the line `keeper.lend`. During
a conversation, up and down pick a reply, the confirm button first finishes
revealing a line and then continues, and the right face button or
Backspace leaves.

Once the boat is lent, walk or swim up to it and press the confirm button to
board. The engine pushes the boat along its heading up to a top speed, the
rudder turns it only while water flows past, and with the engine off it
coasts to a stop and drifts with the wind. The camera swings behind the
moving boat unless you turn it. The boat floats on the swells and rocks
gently when still, and two foam arms spread behind its bow in a V around a
short churn from the motor. Pressing the confirm button again steps off
onto the dock or a beach beside the boat, or into the sea. Left empty, the
boat stays where it was.

## Lighting profiles

`src/lighting.tua` keeps four profiles as plain tables. Each applies
`world.sun:setShadows` and turns the hiker's shadow on or off:

| Profile | Shadows | Map size | Edges | Hiker |
| --- | --- | --- | --- | --- |
| Dynamic | On | 2048 | Soft | Casts a shadow, so the map redraws while the hiker walks |
| Static | On | 2048 | Soft | A dark disc under the feet; the map redraws only when the sun moves |
| Handheld | On | 1024 | Hard | Disc |
| No shadows | Off | — | — | Disc |

A window 480 pixels tall or less starts with Handheld, and a larger one with
Dynamic. Changing a single setting shows the profile as Custom. See
[Choose shadow quality](../../../docs/features/experimental-3d/surfaces.md#choose-shadow-quality)
for what each setting costs.

## Files

| File | Contents |
| --- | --- |
| `src/lowpoly.tua` | Builds faceted meshes: triangles, cones, boxes, roofs and lumpy blobs colored from a palette image |
| `src/island.tua` | Builds the island from its level: the ground from the height map and colors, the trees, rocks, cabin, dock and sea pillar where they are placed, the hiker and glider models, hidden colliders, water and the places of the sea glass. Reshapes the island when the level or its images are saved, or the terraces change |
| `maps/island.json` | The level manifest: the height map and its range, the ground colors by height, the terraces, the water height, and which LDtk objects become which placements |
| `maps/island.ldtk` | For [LDtk](https://ldtk.io) 1.5.3. Its Objects layer places 46 trees, 8 rocks, the cabin, dock, sea pillar, keeper, mooring, the hiker's start and the 5 pieces of sea glass. Its Terrain layer paints where the hillsides keep their slope, step into ramps, or step into walls. Its Drawing and Ground layers paint the ground's texture |
| `maps/island-height.png` | The island's shape: a 45 × 45 16-bit grayscale height map, one pixel per grid corner, black at −2.4 and white at 10.8 |
| `maps/island-ground.png` | The trail, painted in its own colors on a transparent 704 × 704 image, 16 pixels to a world unit. The Drawing layer uses it as a tileset |
| `maps/island-path.png` | The Ground layer's path tiles, 16 pixels square in the trail's colors: four plain tiles, then two of each edge, outer corner and inner corner |
| `src/hiker.tua` | Moves the hiker's character capsule: walking, jumping, gliding, climbing with stamina and swimming. Poses the model on land or aboard and swaps its shadow for a disc |
| `src/boat.tua` | Drives, steers and floats the boat, and keeps its hull off solids with two swept spheres |
| `src/wake.tua` | Drops foam marks behind the boat and draws the wake as ribbons on the water |
| `src/keeper.tdialogue` | The keeper's conversation |
| `src/talk.tua` | Plays the conversation, reveals its lines and lends the boat |
| `src/seaglass.tua` | Places the sea glass, finds the pieces the hiker reaches with a sensor sphere, and spins the rest |
| `src/lens.tua` | The lens settings |
| `src/sunlight.tua` | Moves the sun and warms its color near the horizon |
| `src/lighting.tua` | The lighting profiles and the settings that change them |
| `src/menu.tua` | The settings pages: turns between them and routes the D-pad to the selected setting |
| `src/sea.tua` | The wind and the shore water settings that the sea page changes |
| `src/hud.tua` | Draws settings panels, the page tabs, the hint strip, the stamina pips, the status line, prompts and the conversation panel |
| `src/main.tua` | Input, the settings pages, talking, boarding and driving, the camera that follows the hiker, and focus easing |

The [level importer](../../../docs/features/levels/authoring.md) bakes
`maps/island.json` into `src/generated/island/`: the level module, the
images beside it and `preview.png`, the island seen from above.
`Scene3D.heightmap` reads the island's shape from `maps/island-height.png`.
Paint over it in an image editor and keep it 16-bit grayscale.
`Scene3D.groundMesh` colors it with the manifest's bands: wet sand, sand,
grass speckled with meadow, and snow by height, rock and cliff colors on
facets steeper than 52°, and the ground's texture, drawn pixel by pixel over
the gentle ground.

The manifest's `terrace` block steps the ground above the beach into
shelves 1.2 units apart. The Terrain layer of `maps/island.ldtk` says how
each place steps: the west side rises in ramps, the east side and the crag
in walls, and the middle, where the trail climbs, keeps its painted slope.
Paint the layer's Slope, Ramp and Wall cells in LDtk; the
[terraces guide](../../../docs/features/levels/authoring.md#step-the-ground-into-terraces)
explains how they meet.

The ground's texture comes from two more layers of `maps/island.ldtk`,
which the manifest names in `ldtk.paint`. The Drawing layer stamps
`maps/island-ground.png`, the trail drawn in an image editor, one tile per
cell. Redraw it in Krita or any editor that keeps transparency, and LDtk
and the running game reload it. On the Ground layer, paint Path cells and
LDtk lays tiles from `maps/island-path.png`, with a rim where the path meets
the grass and rounded corners at its ends and turns. A short path leads from
the trail down to the south beach. Paint paths at least two cells wide,
because each tile has a rim on one side only. The
[texture guide](../../../docs/features/levels/authoring.md#paint-the-grounds-texture-in-ldtk)
explains the layers.

Open `maps/island.ldtk` in LDtk to move, add or remove trees, rocks and the
other objects, or to paint terraces and paths. Its level shows `preview.png` as the
background, so build the game once before opening it. Each object's fields set its size, turn or lump
seed. A heading is in degrees clockwise from the map's right edge. Trees,
rocks, the cabin and the hiker's start stand on the ground. The sea glass
and the keeper rest on whatever is under them: the cabin roof, the pillar,
the dock or the ground.

Under `tua dev`, saving the level or one of its images reshapes the running
island in about a second, and the console prints `island: reshaped`. The
hiker's start, the keeper and the mooring move when the game starts again,
and so do changes to the numbers in `maps/island.json`. Without `tua dev`,
start the game again. A reshape places the ground, its
collider, the trees, rocks, cabin, dock and their colliders again, has the
water measure its depths over the new ground and updates the sea glass by
LDtk ID. Moving or reordering a collected piece keeps it collected. Deleting
it removes its stamina pip. A hiker who loses their footing falls until
they land or start swimming. A rider stays aboard the boat.
The Terrain page reshapes the same way. The drawn facets come from the same
heights and split each cell the same way, so the hidden heightfield that
carries the hiker and answers clicks matches them exactly. A click focuses on the facet under the pointer. Hidden boxes block
the cabin walls, the chimney, the trees, the rocks and the pillar, and two
hidden ramps form the roof. Each update moves the hiker's capsule once and
reads the contacts: a face steeper than 50° can be climbed, a floor ends a
fall or a climb, and the water's current level decides when wading turns
into swimming. Far out, an invisible limit stops the swimmer before the
terrain ends.

## Test

From the repository root, `make scene3d-island-replay` replays the keyboard
and mouse controls in LÖVE, including a turn through the settings pages, a
talk with the keeper, and a drive in the boat that ends with a swim. It
opens a window. The replay also checks how the menu turns pages and picks
settings; the conversation's replies and entry points; the boat's top speed,
coasting, steering, stops at the beach and the pillar, floating and wake;
and the hiker's moves: the height of a jump, a glide lasting longer
than a fall, a swim out to sea and back, walking off the dock, climbing onto
the cabin roof and up the pillar, the crag needing one pip more than the
hiker starts with, and finding sea glass. Through the Terrain page, it
checks that the island starts with the terraces painted in LDtk, that even
terraces reshape the ground, its collider, the water depths and the sea
glass, that the hiker stands on the new ground and a swimmer stays put,
that rejected settings keep the old ground, that turning terraces off
restores the painted slopes exactly, that the paint draws in its own layer
by pixel, and that the painted terraces come back exactly. It walks the hiker under each
lighting profile and counts the shadow passes: one per frame for Dynamic,
none for the others. `python3 scripts/render-island-figures.py` renders the
figures in the lens guide from `tests/figures.lua`, the shore figure in the
surfaces guide from `tests/shore-figure.lua` and the repository README's tour
from `tests/tour-figure.lua`. Add `--only tour-figure.lua` to render just one
timeline.
