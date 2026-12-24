---
icon: lucide/mountain
---

# Terrain from height textures

**Status: phases 1 to 3 implemented.** This plan makes a painted height texture the
standard way to shape the ground of a Scene3D game. The texture is also the
backdrop for placing objects in LDtk. The island example is the reference
game for each phase.

## Goal

A developer paints the island in any image editor, saves, and walks on it.
They place trees, rocks, buildings and characters over the same island in
LDtk, save, and see them in the running game. One setting decides how hard
the ground steps between heights, from smooth slopes to flat shelves joined
by cliffs. Every number lives in one place, and every mistake comes with the
fix.

## Decisions

- **The ground is a height grid.** Scene3D already draws and collides with a
  `SceneHeightfield`, answers `surface` and `footprintRange` queries quickly,
  and gives the faceted low-poly look. Grids are cheap on the handheld and
  every terrain tool exports one. They cannot hold overhangs or truly
  vertical walls. Terraces cover cozy games, and cliff wall meshes can follow
  if a game needs them. Voxel and sculpted-mesh terrain cost far more on the
  handheld and complicate collision, for little gain at this scale.
- **The height texture is a grayscale PNG.** 16-bit keeps smooth slopes, and
  8-bit gives a deliberately blocky look. Tua reads the red channel. PGM stays
  supported, and its Lua decoder keeps plain-Lua tests independent of LÖVE.
- **The game decodes the PNG at load.** Heights are not baked into Lua.
  Measured on the Mac with a synthetic island:

  | Map | 16-bit PGM | 16-bit PNG | `PGM.decode` | LÖVE PNG decode |
  | --- | --- | --- | --- | --- |
  | 257×257 | 132 KB | 99 KB | 2.8 ms | 0.7 ms |
  | 1025×1025 | 2.1 MB | 0.76 MB | 43 ms | 8.3 ms |

  LÖVE keeps 16-bit precision (`rgba16` image data). A baked Lua module is
  2.7 times the size of the binary PGM, and the 1 MiB limit on generated Lua
  stops a 513×513 map from building at all.
- **Pixels are grid corners.** A W×H image makes (W−1)×(H−1) cells, as the
  level importer's PGM height maps do. Columns run along +X and rows along +Z,
  starting at the top-left corner, as in LDtk.
- **Hardness is a terrace setting.** `terrace = { step, hardness, base }`
  raises shelves every `step` world units above `base`. With hardness 0 the
  painted slope is unchanged. At 1 each shelf is flat and the rise happens
  between two neighboring samples. Between them, the rise takes the middle
  `1 - hardness` of each step. The terraced heights feed both drawing and
  collision, so walking, climbing, swimming and boats match what is drawn.

## Phases

Each phase ends with tests, docs, a run on the Mac and the handheld, and its
own commit.

### 1. Base PNG terrain (implemented)

- `Scene3D.heightmap(image, settings)` returns a `SceneHeightfield`. The image
  is a path, LÖVE image data or a decoded PGM. The settings give the world
  heights of black and white (`low`, `high`), the `spacing` between samples,
  an optional origin (the map is centered by default) and an optional
  `terrace`. `field:grid()` reports the size that came from the image.
- The island's shape moved from code to `src/assets/island-height.png`, baked
  once from the old height function. Props now rest on the drawn facets
  rather than on the smooth function between them, a difference of a few
  centimeters except on the crag.
- Tests: plain-Lua fixtures with a decoded PGM and a stand-in image cover
  orientation, range mapping, centering, the grid copy, terrace edges and
  invalid input. The island replay keeps its movement, climbing, swimming and
  boat checks. `scripts/render-terrain-figures.py` draws the hardness figure
  with the shipped runtime.

### 2. Ground styling (implemented)

- `Scene3D.groundMesh(field, style)` draws any heightfield as flat-shaded
  facets with one color each: height `bands`, each with an optional `cliff`
  color above `cliffAngle` and a `speckle` of a second color, and an optional
  `paint` PNG whose opaque pixels color the gentle facets under them.
- It returns a mesh asset for a model part rather than styling
  `world:addTerrain`. Terrain drawn by `addTerrain` takes one material color,
  while a model part takes the daylight ramp and shadows that the rest of a
  cozy scene uses. The field stays the hidden collider.
- The speckle picks facets with an exact integer hash, so the Mac and the
  handheld speckle the same facets.
- The island's ground rules moved from code to these settings and
  `src/assets/island-ground.png`, a 176 × 176 trail image baked once from
  the old trail rule. Its scatter still keeps trees clear of the trail's
  center line: no clearance from the painted pixels reproduced the old tree
  layout, which the replay test depends on. Phase 4 places the trees by hand
  and retires that list.
- Tests: plain-Lua fixtures cover band choice, cliffs and `cliffAngle`,
  paint over gentle facets only, a repeatable speckle share with every row
  and column mixed, palette ownership and invalid styles.
  `scripts/render-terrain-figures.py` also draws the ground-colors figure.

### 3. Live terrain loop (implemented)

- The island loads its height and paint PNGs through an `Assets` manager.
  `tua dev` already copied saved images and signaled the game, and the
  manager reloads changed files and counts a revision. No new watcher was
  needed.
- When the revision changes, the island places its ground model, collider,
  props and their colliders again from the new images. It builds them before
  removing the old ones, so an unreadable image keeps the old ground. The new
  `pond:setTerrain(field)` has the water measure depths over the new ground.
  The game moves the sea glass and stands the hiker on the first surface
  under them, unless they ride the boat or swim in deep water.
- Measured on the Mac: the reshape takes about 22 ms, and a saved image
  reaches the screen in 0.73 to 0.78 s. Most of that is `tua dev`: about
  170 ms before the watcher reports the save and about 440 ms rebuilding the
  project's 18 files, although only an image changed.
- The island's Terrain page turns terraces on and changes their step and
  hardness through the same reshape.
- `tua dev` refused to start games whose `main` ends with `return`, which
  the island and 13 other examples do for their replay tests. It now puts
  its install call on that line, before the `return`.
- Tests: the island replay drives the Terrain page and checks the ground,
  its collider, the water depths, the sea glass, a standing hiker, a
  swimmer left in place, a rejected setting and an exact return to the
  painted slopes. A LÖVE fixture covers `setTerrain` drying and wetting
  ripple cells, and a CLI test covers the hook before a closing `return`.

### 4. Placement in LDtk

- The level importer accepts a PNG `heightMap` and takes the grid size from
  the image instead of repeating it in the manifest. (Implemented: the PNG
  ships beside the generated module, `level.heightMap` gives its path and
  range, and a grid without an `origin` is centered as Scene3D centers a
  height map.)
- It writes a shaded preview of the terrain, water and ground bands at the
  LDtk level's pixel size, for use as the level background. It checks the LDtk
  level size and states the exact size to set on a mismatch. (Implemented: the
  manifest's `ground` style and `water` height reach the game as
  `level.ground` and `level.water`, and the preview colors each facet by the
  same rules as `Scene3D.groundMesh`.)
- Prefab keys become a typed union generated from the manifest and the LDtk
  entity definitions, so `level:placements("tre")` is a compile error with a
  suggestion, and the editor completes the names. (Implemented as fields:
  1.0 documents `placements(prefab: string)`, and narrowing it would break
  callers that pass a string variable. `level.placed.tree` has one field per
  mapped key, placed or not, and `placements` keeps serving keys known only at
  run time. Type errors that list the valid keys or literals now name the
  closest one, which also covers input action names.)
- The island's trees, rocks, cabin, keeper, sea glass, mooring and start point
  move to `maps/island.ldtk`. Placed objects take their height from the
  terrain. (Implemented, with the dock and sea pillar too. Trees, rocks, the
  cabin and the start stand on the ground; the sea glass and the keeper rest
  on whatever is under them. Saving the LDtk file reshapes the running
  island. The start, keeper and mooring, and numbers changed in the
  manifest, apply on restart: a hot reload keeps the data in a module's
  tables.)
- Checked with LDtk 1.5.3: it opens `maps/island.ldtk` with the preview as
  the level background, and a file it saved after an entity was moved
  imports with the new position. LDtk rounds the `__value` of a float field
  to three decimals and keeps the full number in `realEditorValues`, which a
  heading does not need. With a release build of `tua`, a saved LDtk file
  reaches the running island in about 0.97 s and a saved paint image in
  about 0.84 s. The preview is written at the default PNG compression: the
  best compression saved 3% of its size and took about 0.25 s longer in a
  debug build. LDtk redraws a regenerated preview while the project is
  open, and logs "Image updated: preview.png".

### 5. Starter and tutorial

- A scaffold command, for example `tua level new island --terrain`, writes a
  starter height PNG, the manifest, the `tua.toml` pipeline and an LDtk
  project with the grid, an Entities layer with common objects and the
  preview background. (Implemented: Start, Tree and Rock, with a few placed
  on a 32 × 32 island. Without `--terrain`, a flat 32 × 18 level in LDtk's
  pixels for 2D games. LDtk 1.5.3 opens both without asking to re-save.)
- A tutorial builds an island from a height map, with the island as the
  finished example.

### 6. Mixed terraces and finer paint (implemented)

- Terraces follow contour lines. With hardness 1, shelves meet at vertical
  walls on the halfway lines, which `groundMesh` draws in the cliff color,
  every other shelf a little darker. The collider samples the terraced
  ground `detail` times per pixel (4 by default), so a wall stops the
  player within a quarter of a pixel of where it is drawn. Heights at the
  height map's pixels are unchanged.
- `terrace.hardnessMap` gives each grid corner its own hardness, so one
  terrain mixes painted slopes, ramps and walls. A corner blends the two
  nearest shapes, so a wall can fade into a ramp across a few pixels.
- Ground paint draws pixel by pixel in a cutout layer over the facets, so
  a trail keeps the shape it was painted with. `paintEdges = "facet"` keeps
  per-facet paint.
- The level importer bakes a `terrace` block into `level.terrace`. An LDtk
  IntGrid layer, mapped in `ldtk.terrace` to slope, ramp, wall or a number,
  writes `hardness.png`; each corner averages the cells around it. The
  preview cuts the same shelves and draws a line along each wall's top.
  `tua level new --terrain` adds an empty Terrain layer whose unpainted
  cells keep the painted slope.
- Measured on the Mac from the island's 45 × 45 map: the terraced collider
  builds in about 9 ms, and the ground mesh with its paint layer in about
  19 ms with hardness 0.6.
- The island paints its terraces on a Terrain layer in `maps/island.ldtk`:
  ramps on the west side, walls on the east side and the crag, and the
  painted slope where the trail climbs. Its trail is a 704 × 704 image, 16
  pixels to a world unit, with a soft rim and pebbles. The Terrain page
  switches between the painted terraces, even ones and none, and between
  paint by pixel and by facet.

### 7. Ground texture in LDtk (implemented)

- The shape stays in the height map and the Terrain layer; the texture
  drawn on it moves into LDtk layers. `ldtk.paint` names Tiles, IntGrid and
  Auto layers, and the importer draws their saved tiles into `ground.png`
  in LDtk's layer order, with flips, opacity and layer offsets, over the
  manifest's base paint. It reads the tiles LDtk saved and runs no rules
  itself, so every rule option LDtk offers works.
- A drawing from any image editor works as a tileset. LDtk watches tileset
  images and redraws them when they change, and `tua dev` rebuilds the
  level, so an edit in Krita reaches both.
- The preview leaves the painted layers out, because LDtk draws them over
  it, live, before the level is saved.
- `tua level new --terrain` adds an empty Ground layer with path tiles and
  rules for edges and corners. The island's Drawing layer stamps its trail
  image, and its Ground layer paints a path to the south beach with the
  same tiles.

## Later, with evidence

- Copy an image-only change without rebuilding the project's code, which
  would cut the save-to-screen time on the Mac to about 0.3 s.
- Sculpting brushes inside the running game that write back to the PNG
  through `tua dev`.
- Have `tua dev` mark modules that asset pipelines generate, and have the
  game replace their data in place on reload, so numbers changed in a level
  manifest apply without a restart.
- An LDtk IntGrid of height levels as a coarse height source, softened by
  hardness.
- A Terrain layer finer than the level grid, for walls and trails narrower
  than two cells. Mapped IntGrid layers must share the level's grid today.
- Mipmapped or filtered paint, if paint much finer than the screen shimmers
  in practice.
- Tilesets whose tile size differs from their layer's grid, which LDtk
  draws scaled. The importer asks for one size today.
- Larger worlds: chunked terrain and distance detail, measured on the
  handheld first.

## Open questions

- Whether terraces should leave the seabed smooth by default, or always
  start at `base`.
