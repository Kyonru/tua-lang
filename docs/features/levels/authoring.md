---
icon: lucide/map
---

# Author a level with PNG, PGM and LDtk

Use `builtin = "level"` to turn painted maps and LDtk entities into a typed
module your game can load. It supplies world positions, stable placement IDs,
height samples and distance along paths. Your game chooses the sprites, meshes,
collision shapes and other behavior for each prefab key. The module also runs
in plain Lua with Scene3D disabled.

| What do you want to edit? | Author it with | What the game receives |
| --- | --- | --- |
| One post or tree per mark | [Painted props](#paint-props-scatter-cover-and-sample-height) | A prefab key and a position at the center of each marked cell |
| A patch of reeds or wheat | [Painted cover](#paint-props-scatter-cover-and-sample-height) or an LDtk IntGrid | Deterministic placements inside each cell |
| A named landmark or boat route | [LDtk entities and Point fields](#place-entities-and-draw-routes-in-ldtk) | An instance ID, optional heading and ordered waypoints |
| The shape of the ground | [A PNG or PGM height map](#shape-the-ground-with-a-height-map) | A PNG to load with `Scene3D.heightmap`, or world-space heights at the grid intersections |
| Where the ground steps into ramps or walls | [An LDtk IntGrid or a grayscale PNG](#step-the-ground-into-terraces) | Terrace settings and a hardness map for `Scene3D.heightmap` |
| A trail, plaza or flower bed drawn on the ground | [LDtk tile layers](#paint-the-grounds-texture-in-ldtk), a PNG from any image editor, or both | One image, drawn over the ground by `Scene3D.groundMesh` |

## Start a level

In a project made with [`tua init`](../../tooling/cli.md#init), run:

```sh
tua level new island --terrain
```

| File | What it holds |
| --- | --- |
| `maps/island.json` | The manifest: the height map's range, the ground colors, the water height, the terraces, and which LDtk objects become which placements |
| `maps/island-height.png` | A starter island: a 33 × 33 16-bit grayscale height map, black at −2 and white at 8, with water at 0 |
| `maps/island.ldtk` | An LDtk 1.5.3 project with one 512 × 512 level on a 16-pixel grid. Its Objects layer holds a Start with a `Heading`, and Trees and Rocks with a `Size`, with a few of each already placed. Its empty Terrain layer is for [painting terraces](#step-the-ground-into-terraces), and its empty Ground layer for [painting paths](#paint-the-grounds-texture-in-ldtk) |
| `maps/island-path.png` | The Ground layer's path tiles: 16-pixel squares in sand colors, with plain tiles, edges and corners for its rules |

It also adds the `island` level pipeline to `tua.toml` and `/src/generated/`
to `.gitignore`. Run `tua build` once, so that the
[preview](#color-the-ground-and-preview-it-in-ldtk) exists, then open
`maps/island.ldtk` in LDtk and place objects over the island. In the game,
`local island = require("generated.island.level")` gives `island.placed.tree`
and the other placements, and `island.heightMap` gives the image and range for
[`Scene3D.heightmap`](../experimental-3d/surfaces.md#shape-terrain-from-a-height-image).
Paint the height map in an image editor to reshape the island, paint Ramp
or Wall cells on the Terrain layer to step it into terraces, and paint Path
cells on the Ground layer to lay a path.

Without `--terrain`, the level is flat: 32 × 18 cells of 16 world units, with
the origin at the map's top-left corner, so a placement's `x` and `z` are its
pixel position in LDtk. That suits a 2D LÖVE game.

Use up to 40 lowercase ASCII letters, digits and underscores for a level
name. Start with a letter. The command stops before writing if any starter
file exists or if a pipeline already uses the name. Each pipeline needs its
own output directory. The command also rejects directories that contain
another pipeline’s output or sit inside it.

## Build the harbor example

The repository includes a complete 3 × 2 level in `examples/love/authored-level/`. A painted post and reeds share the map with a beacon placed in LDtk.
A boat can follow the channel through the beacon’s ordered waypoints. To run
the example from the repository root, use a checkout containing
`examples/love/authored-level` (commit `d496602e` or later on `experiment/scene3d`)
and put its release compiler and Lua on your path. To build and select that
compiler in a POSIX shell, run `cargo build --release -p tua-cli` followed by
`export PATH="$PWD/target/release:$PATH"` from the repository root:

```sh
cd examples/love/authored-level
tua build
(cd build && lua main.lua)
```

The expected output is `Harbor level checks passed`.

### Check the generated level report

After a successful build, open `src/generated/harbor/level-info.txt`. It lists
grid scale and axes, mapped sources and LDtk layers, the PNG palette, placement
counts by prefab and point counts and lengths by path. For the harbor, expect
**5 placements** (1 beacon, 1 post, 3 reeds) and **channel: 3 points, 6.00
world units**. Waypoints do not count as placed objects. With a paint legend,
the importer also writes `palette.txt`. Edit the source maps or manifest and
rebuild. A rejected edit reports the error and preserves the last good bake.

### Try a reversible map edit

Open the harbor manifest and change the reed rule's `count` from 3 to 4. Save it
and run `tua build --build-report` from the example directory. In
`src/generated/harbor/level-info.txt`, expect four reeds and six placements.
The channel still has three waypoints and a length of six world units. This
changes plant density without moving the post or changing the boat's route.

The example program asserts the original reed count. Restore `count` to 3,
build again, then run `(cd build && lua main.lua)` to verify the original map.

## Configure the level importer

In `tua.toml`, list exactly one level manifest (`.json`) and declare every file
it reads. Pipeline input paths and glob patterns are relative to the project
root. Put source maps outside `src` and choose a dedicated generated directory
inside it. The output directory below gives the module name
`generated.harbor.level`.

```toml
source = "src"
out = "build"
target = "lua51"

[[asset_pipelines]]
name = "harbor"
builtin = "level"
inputs = ["maps/harbor.json", "maps/props.png", "maps/cover.png", "maps/bed.pgm", "maps/harbor.ldtk"]
output = "src/generated/harbor"
```

The manifest below is `maps/harbor.json`. File references inside it are relative
to that manifest. For an external LDtk level, also declare its `.ldtkl` file
in the pipeline inputs (for example, `maps/levels/*.ldtkl`). LDtk resolves
`externalRelPath` relative to the `.ldtk` project file. Saving either declared
file invalidates the level import.

```json
{
  "version": 1,
  "width": 3,
  "height": 2,
  "origin": { "x": -3, "z": 11 },
  "unitsPerCell": 2,
  "seed": 73,
  "props": { "source": "props.png", "palette": { "#956541": { "prefab": "post" } } },
  "cover": { "source": "cover.png", "palette": { "#2F9058": { "prefab": "reed", "count": 3 } } },
  "heightMap": { "source": "bed.pgm", "min": -1, "max": 9 },
  "ldtk": {
    "source": "harbor.ldtk",
    "level": "Harbor",
    "entities": {
      "layer": "Objects",
      "prefabs": { "Beacon": { "prefab": "beacon", "heading": "Heading", "points": "Bends" } }
    },
    "paths": {
      "layer": "Objects",
      "definitions": { "Beacon": { "name": "channel", "points": "Bends" } }
    }
  }
}
```

The required fields are `version` (currently 1) and a positive
`unitsPerCell`. Each cell is square. Give the positive integer `width` and
`height` in cells, unless a [height map](#shape-the-ground-with-a-height-map)
gives them. The optional `origin`, with numeric `x` and `z`, is the grid's
upper-left corner; without it the grid is centered on the world origin, as
`Scene3D.heightmap` centers a map. The remaining fields select sources.
The optional unsigned 32-bit `seed` defaults to zero.

## Paint props, scatter cover and sample height

| Source | How to author it | Identity and result |
| --- | --- | --- |
| `props` PNG | One pixel per cell. Each palette color maps to one prefab. | One placement at the cell center. Its ID is `props:column:row`. Moving the pixel changes the ID. |
| `markers` array | Supply `id`, `prefab`, `column` and `row` per marker as an alternative to painted props. | The supplied ID follows the marker when you edit its cell. |
| `cover` PNG | Map each palette color to a prefab and optional positive integer `count` (default 1). | The bake scatters that many placements in the cell. IDs are `cover:column:row:index`, starting at index 0. |
| `heightMap` | Supply a grayscale PNG or a P2 (ASCII) or P5 (binary) PGM, plus numeric world heights `min` and `max`. | One Y sample per **corner**, so the image is one column wider and one row taller than the cell grid. See [Shape the ground with a height map](#shape-the-ground-with-a-height-map). |
| `cornerHeights` | Provide the corner samples directly as rows of world-space Y values, as an alternative to a height map. | The outer row and column are queryable. Omitting both height sources gives Y = 0 at every corner. |

Paint at native resolution with a one-pixel pencil, opaque exact RGB colors
and antialiasing off. Alpha zero is empty. The importer reports the file,
zero-based pixel coordinates and RGBA for an unknown color or partial alpha.
Cover offsets depend on the seed, cell and item index. Editing one cell
preserves positions and IDs elsewhere. Changing the seed changes the offsets.

## Shape the ground with a height map

A height map has one pixel per grid corner, so its size sets the grid: a 45 ×
45 image makes 44 × 44 cells, and the manifest can leave out `width` and
`height`. A size given in the manifest must match, and the importer names the
size to set when it does not. Black is the world height `min` and white is
`max`.

For a **PNG** height map, `max` must be greater than `min`. The game decodes the image at load, as the
[Scene3D height map guide](../experimental-3d/surfaces.md#shape-terrain-from-a-height-image)
recommends. The importer copies it beside the
generated module as `height.png` and reads its red channel, at 8 or 16 bits,
for its own checks. `level.heightMap` holds the image's path in the game and
its height range. Pass them to `Scene3D.heightmap` with the grid's spacing
and origin, so every number comes from the manifest:

```tua
local island = require("generated.island.level")
local map = island.heightMap
local ground = Scene3D.heightmap(map.image, {
  low = map.low,
  high = map.high,
  spacing = island.unitsPerCell,
  originX = island.origin.x,
  originZ = island.origin.z,
})
```

A **PGM** height map is baked into the module as corner heights, which
`level:corner` returns. It suits small maps and plain Lua, where no image
decoder is available. `level.heightMap` is nil, and with a PNG height map
`level:corner` raises an error that points to `level.heightMap`.

`level-info.txt` names the height map's format and the lowest and highest
corner heights, to check `min` and `max` against the ground you painted.

## Step the ground into terraces

A `terrace` block steps a PNG height map into
[shelves along its contour lines](../experimental-3d/surfaces.md#choose-how-hard-the-terrain-steps).
Its `step`, `hardness`, `base` and `detail` are those of `Scene3D.heightmap`;
`base` defaults to the height map's `min` and `detail` to 4:

```json
"terrace": { "step": 1.2, "hardness": 0.6, "base": 0.3 }
```

`level.terrace` holds the settings for the game. Pass it with the height
map, so the drawn ground, the collider and the preview all have the same
shelves:

```tua
local ground = Scene3D.heightmap(map.image, {
  low = map.low,
  high = map.high,
  terrace = island.terrace,
})
```

To choose where the ground keeps its slope, steps up in ramps or stands in
vertical walls, paint an IntGrid layer in LDtk and map its values in
`ldtk.terrace`:

```json
"ldtk": {
  "source": "island.ldtk",
  "level": "Island",
  "terrace": {
    "layer": "Terrain",
    "values": { "0": "slope", "1": "slope", "2": "ramp", "3": "wall" }
  }
}
```

Each value maps to `"slope"`, the painted slope; `"ramp"`, the terrace's own
`hardness`; `"wall"`, vertical walls; or a hardness from 0 to 1. Value 0 is
the unpainted cells, which take the terrace's `hardness` unless the mapping
names them. In LDtk, select the layer and paint with left click, erase with
right click, drag a rectangle with Shift, and fill an area with Shift+click.

The height map's pixels are grid corners and the layer's cells lie between
them, so each corner takes the average hardness of the cells around it. A
wall cell next to a slope cell gives their shared corners a hardness of one
half, a lower wall that fades into the slope. Paint walls at least two cells
wide for full height, and paint a trail two cells wide with Slope to keep
walls off it. The importer writes the corners into `hardness.png` beside the
module, and `level.terrace.hardnessMap` names it.

Instead of an LDtk layer, `terrace.hardnessMap` can name a grayscale PNG the
size of the height map, one pixel per corner, which the importer copies
beside the module. Black keeps the painted slope, the terrace's `hardness`
makes ramps and white makes walls. Use one source of hardness, not both.

`level-info.txt` reports the terrace and where its hardness comes from,
with the number of painted cells. [`tua level new --terrain`](#start-a-level)
starts with a terrace of step 1 above the beach and an empty Terrain layer,
whose unpainted cells keep the painted slope.

## Color the ground and preview it in LDtk

A `ground` style colors the ground the way
[`Scene3D.groundMesh`](../experimental-3d/surfaces.md#color-the-ground) does:
height bands, cliff colors on steep facets, a speckle and a painted image.
Colors are hex strings and `cliffAngle` is in degrees. `water` is the height
of still water. Both reach the game through the generated module, and the
importer draws them into a preview of the level seen from above:

```json
"water": 0,
"ground": {
  "bands": [
    { "top": 0.55, "color": "#F2DBA3" },
    { "top": 7, "color": "#8FC966", "cliff": "#94858F", "speckle": { "color": "#73B35C", "share": 0.35 } },
    { "color": "#F7F7FF" }
  ],
  "cliffAngle": 52,
  "paint": "island-ground.png"
},
"preview": {}
```

`level.ground` is a style for `Scene3D.groundMesh`, with colors as RGB
numbers, `cliffAngle` in radians, and the paint copied beside the module as
`ground.png`. The paint draws pixel by pixel; set `"paintEdges": "facet"` to
color whole facets instead. `level.water` is the water height. Declare the
paint image in the pipeline inputs, like the height map:

```tua
local ground = Scene3D.groundMesh(field, island.ground)
```

With `preview`, the importer writes `preview.png` beside the module. It draws
each facet in the color the game gives it, shaded by a light from the upper
left, with the paint over it, and tints the ground under `water` by its
depth, with a light line where water meets land. With a terrace, it cuts the
facets into shelves as the game does and draws a line along the top of each
wall, fainter for lower walls. Without a `ground` style, it shows sand just
above the water, grass above and rock on slopes too steep to walk.

The preview has `pixelsPerCell` pixels per grid cell, 16 by default. With an
LDtk source, it fills the selected LDtk level instead, so the level must be a
whole number of pixels per cell; the importer names the size to set when it
is not. In LDtk, open the level's settings and choose `preview.png` as its
background image, unscaled. Paths in LDtk are relative to the `.ldtk` file,
for example `../src/generated/island/preview.png`.

The preview is copied into the build with the rest of the generated folder.
The island's 704 × 704 preview takes about 160 KB.

The [island example](https://github.com/Kyonru/tua/tree/main/examples/3d/scene3d-island)
keeps its height map, ground colors, terraces and water in
`maps/island.json`, and its trees, rocks, buildings and characters in
`maps/island.ldtk`, over this preview. The same LDtk level's Terrain layer
steps the island's west side into ramps and its east side into walls, and
its Drawing and Ground layers [paint the trail and a path](#paint-the-grounds-texture-in-ldtk).

## Paint the ground's texture in LDtk

The height map and the terraces give the ground its shape. Its texture is
what is drawn on that shape: a trail, a plaza, a flower bed. `ground.paint`
names one PNG for it, drawn in any image editor. `ldtk.paint` draws it in
LDtk layers instead, or over that PNG, so each part of the texture keeps its
own layer, beside the objects and the terrain cells:

```json
"ldtk": {
  "source": "island.ldtk",
  "level": "Island",
  "paint": { "layers": ["Drawing", "Ground"] }
}
```

`ldtk.paint.layers` names LDtk layers that hold tiles:

- **A Tiles layer** holds tiles placed by hand from a tileset. A tileset is
  any PNG cut into squares, so a drawing from Krita, Aseprite or another
  editor can be one. To place a whole drawing where you drew it, select every
  tile of its tileset and stamp them once in the level's upper-left corner.
- **An IntGrid layer with a tileset and auto-layer rules** lets you paint
  cells while LDtk lays the tiles: edges where a path meets the grass,
  corners at its turns and a random variant in between. Paint with left
  click and erase with right click, as on the Terrain layer.
- **An Auto layer** lays tiles by rules that read another IntGrid layer's
  cells.

The importer draws the layers' tiles in LDtk's order, the top layer over the
ones below, with each tile's flips and opacity. It writes them as
`ground.png` beside the module, for `level.ground.paint`. With `ground.paint`
as well, the tiles draw over that image, so its size and the LDtk level's
size must be whole multiples of one another. The game draws a pixel of the
texture where its alpha is at least one half, so a tile's clear pixels show
the ground's colors. LDtk's eye button and layer opacity change only LDtk's
view: the importer draws every listed layer in full.

The texture stretches over the whole grid at the LDtk level's size. The
island's 704 × 704 level gives 16 pixels per world unit. A painted layer's
grid can be finer than the level's cells, to place smaller tiles, but each
tileset's tile size must match the grid of the layer that uses it. LDtk
saves the tiles its rules lay in the `.ldtk` file, and the importer reads
the saved tiles; save in LDtk after changing rules.

Declare each tileset image in the pipeline inputs, like the paint image.
LDtk reloads a tileset image when it changes, and `tua dev` rebuilds the
level when the image or the LDtk project is saved, so a drawing edited in
Krita updates in LDtk and in the running game. The preview leaves these
layers out, since LDtk draws them over it. `ldtk.paint` needs a `ground`
block with bands, and `level-info.txt` names the layers and the texture's
size.

A level from `tua level new --terrain` has an empty Ground layer with
path tiles. Its rules put outer corners first, then edges, inner corners
and the middle, each stopping at the first match, so every Path cell gets
one tile. Each tile has a rim on one side, so paint paths at least two
cells wide. Draw over the path tiles to change their look, or give the
layer another tileset and rules. The island example's Drawing layer stamps
its trail, drawn in an image editor, and its Ground layer paints a path
down to the beach with the same tiles.

## Place entities and draw routes in LDtk

The adapter reads LDtk JSON **1.5.3**. Select one uniquely named level. Mapped
layers must match the manifest’s cell dimensions and the level’s pixel extent;
when they do not, the importer names the level size to set in LDtk.

- **Entities.** In `entities.prefabs`, keys are LDtk definition names and
  `prefab` is the key your game queries. The instance IID becomes the placement
  ID. Moving the existing instance preserves it. Optional `heading` names an
  Int or Float field in degrees. Optional `points` names an `Array<Point>`
  field. The importer returns points in field order. To carry a numeric setting
  per instance, add `"numbers": ["Rate"]` to its prefab rule and define `Rate`
  as an Int or Float on the entity. Read the mapped value by that same name
  in the placement’s `numbers` table.
- **Entity references.** Use `"refs": ["Door"]` on an entity rule to
  read a required, non-null `EntityRef` field. Its target must be mapped in the
  selected layer, level and world. Read the target IID as
  `assert(placement.refs).Door`. A field name can appear only once across
  `numbers` and `refs` in a rule. See [Connect authored objects](prefabs.md#connect-authored-objects).
- **Cover.** To use IntGrid instead of a cover PNG, configure `ldtk.cover.layer`
  and `ldtk.cover.values`. Each positive IntGrid value maps to a prefab and
  optional count just like a cover palette entry. Unmapped values and unmapped
  entity definitions are skipped.
- **Terraces.** `ldtk.terrace` reads an IntGrid layer of terrace hardness;
  see [Step the ground into terraces](#step-the-ground-into-terraces). Its
  layer must not be offset, and every painted value must be mapped.
- **Ground texture.** `ldtk.paint` reads the tiles of Tiles, IntGrid and
  Auto layers; see [Paint the ground's texture in LDtk](#paint-the-grounds-texture-in-ldtk).
  Its layers may be offset and may use any grid size.
- **Ownership.** Choose painted props or inline markers. Either may coexist
  with LDtk entities when their prop prefab keys are disjoint. Choose one
  cover source and one height source per level. Every placement ID must be
  unique across the level. IDs and prefab keys may use ASCII letters, digits,
  underscores, hyphens, periods and colons.
- **Paths.** Each entry in `paths.definitions` must match exactly one entity
  of that definition on the named Entities layer. Its `points` field is an
  `Array<Point>`. Its `name` is the unique runtime path key. The path starts
  at the first waypoint. The beacon pivot independently positions the beacon.

The importer derives the types of `refs` and `numbers` from the manifest.
When a table is present, only fields shared by every rule emitting that
table are guaranteed. For example, if switches reference `Door` and cameras
reference `Target`, both keys are optional. Use `assert(links.Door)` where
your game requires it. Unknown keys and dynamic lookups also need a nil check.

## Convert map coordinates to world positions

Columns increase along world **+X** to the right. Rows increase along **+Z**
down the map. The origin (−3, 11) is the upper-left **corner** and the spacing is two
world units. Grid indices start at zero. Tua arrays of placements and waypoints
start at one.

| Harbor input | Conversion | World result |
| --- | --- | --- |
| Post pixel at column 2, row 1 | Add half a cell along each axis, then scale and add the origin | X = −3 + (2 + 0.5) × 2 = **2**, Z = 11 + (1 + 0.5) × 2 = **14** |
| PGM sample at column 2, row 1 | Apply spacing directly to the corner indices. Map sample 6 of the PGM header maximum 10 into [−1, 9]. | **(X, Y, Z) = (1, 5, 13)**. The 3 × 2 grid uses 4 × 3 samples. |
| Beacon pivot at LDtk pixel (6, 9) | Add total layer offset (+2, −1) once, divide by 16 pixels per cell, then apply spacing and origin | **(X, Z) = (−2, 12)**. LDtk’s `px` already includes the entity pivot. |
| Channel waypoints at cells (0, 0), (2, 0), (2, 1) | Convert each cell center to pixels and apply the same layer offset and world transform | Starts at **(−1.75, 11.875)**, travels 4 units east, then 2 along +Z. |

The mapped Heading value is **30 degrees**. Tua passes this number through.
For a game using +X as zero and clockwise rotation on the map, convert the
degrees to radians and use cosine for the X direction and sine for Z.
A placement supplies horizontal coordinates. A game that needs ground contact
samples its terrain at that world position.

## Query placements, corners and paths

The generated module exposes `version`, `width`, `height`, `origin`,
`unitsPerCell`, and these fields and methods. In the table, **XZ** denotes a
record with numeric `x` and `z` fields. It also exports the `Placement` and
`Placements` types, so a function can take one placement:
`function plant(placement: level.Placement)` after
`local level = require("generated.island.level")`.

| Call | Result | Boundary behavior |
| --- | --- | --- |
| `level.placed.<prefab>` | For each prefab key the manifest maps to, an array of records with `id: string`, `x: number`, `z: number`, optional numeric `headingDegrees` and optional array of XZ `points`. A manifest that maps numeric entity fields also exposes them by name in `numbers`. Mapped entity references expose target IDs in `refs`. | A key with nothing placed has an empty array. A misspelled key fails the type check. The diagnostic suggests a name when there’s a close match. The editor completes the keys. Write keys that are not Lua names in brackets, such as `level.placed["sea-glass"]`. Treat the shared records and arrays as read-only. Use the ID to persist game state. After a [hot reload](../../tooling/hot-reload.md), `placed` and `placements` serve the new arrays; arrays the game kept from before stay as they were. |
| `level:placements(prefab: string)` | The same array as `level.placed`, for a key known only at run time. | An unknown prefab yields an empty array. |
| `level:corner(column: number, row: number)` | A record with numeric `x`, `y` and `z`. | Accepts integer columns 0 through width and rows 0 through height, inclusive. Invalid indices raise an error, and so does a level whose heights are a PNG. |
| `level.heightMap` | With a PNG height map, a record with the image's `image` path and its `low` and `high` world heights; otherwise nil. | Load the image with `Scene3D.heightmap`. |
| `level.ground` | With a `ground` style, a style for `Scene3D.groundMesh`; otherwise nil. | Colors are RGB numbers from 0 to 1 and `cliffAngle` is in radians. |
| `level.water` | The manifest's `water` height, or nil. | — |
| `level:path(name: string)` | Path with numeric `length` in horizontal world units and a `sampleDistance` method. | An unknown name raises an error. Consecutive duplicate waypoints collapse during baking. At least two distinct points must remain. |
| `path:sampleDistance(distance: number)` | Two XZ records, position followed by unit tangent. | Clamps to the endpoints. An exact interior bend uses the outgoing tangent. The final endpoint uses the last segment’s tangent. |

This is the harbor’s complete `src/main.tua`. At distance 5, the boat is one
unit past the bend and heading along +Z. For constant horizontal speed, advance
distance by speed in world units per second times elapsed seconds.

```tua
local harbor = require("generated.harbor.level")

local post = harbor.placed.post[1]
assert(post.id == "props:2:1" and post.x == 2 and post.z == 14)
assert(#harbor.placed.reed == 3)

local beacon = harbor.placed.beacon[1]
assert(beacon.x == -2 and beacon.z == 12 and beacon.headingDegrees == 30)
local bends = assert(beacon.points)
assert(#bends == 3 and bends[1].x == -1.75 and bends[1].z == 11.875)

local bed: { x: number, y: number, z: number } = harbor:corner(2, 1)
assert(bed.x == 1 and bed.y == 5 and bed.z == 13)

local channel = harbor:path("channel")
local distance: number = 5
local position, tangent = channel:sampleDistance(distance)
assert(channel.length == 6 and position.x == 2.25 and position.z == 12.875)
assert(tangent.x == 0 and tangent.z == 1)
print("Harbor level checks passed")
```

For importer errors and unexpected rebuilds, see [Troubleshoot a level edit](troubleshooting.md).
