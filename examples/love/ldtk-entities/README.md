# From LDtk’s Entities sample to Tua

Run the map in LÖVE and hover over a marker to see its LDtk name, the Tua
expression that finds it and the values the game receives. The orange lines
trace enemy patrols. The purple line connects two teleporters. Hold **Tab**
to compare the Inca artwork with the collision grid underneath it.

The build uses Tua and Python 3.8 or later (`python3`, standard library only).
The built example runs in LÖVE 11. From this directory, run

```sh
tua build
love build
```

![Inca tiles behind an enemy at (232, 256) with 10 life and five patrol points](../../../docs/assets/examples/ldtk-entities.png)

## Follow one enemy

1. Open [Entities.ldtk](maps/Entities.ldtk) in LDtk. In the `GameEntities`
   layer of `Entities_demo`, the enemy at pixel (232, 256) has an integer
   `life` of 10 and an array of five `patrol` points.
2. [tua.toml](tua.toml) runs the built-in `level` pipeline. The
   [manifest](maps/entities.json) gives the LDtk definition `Enemy` the Tua
   key `enemy` and selects its fields with this rule.

   ```json
   { "Enemy": { "prefab": "enemy", "numbers": ["life"], "points": "patrol" } }
   ```

3. `tua build` writes the typed module to `src/generated/entities/level.tua`.
   [main.tua](src/main.tua) reads the placements and draws them. You can
   inspect the first enemy with this Tua code.

   ```tua
   local level = require("generated.entities.level")
   local enemy = level.placed.enemy[1]
   local patrol = assert(enemy.points)

   print(enemy.x, enemy.z, assert(enemy.numbers).life) -- 232, 256, 10
   print(#patrol, patrol[1].x, patrol[1].z) -- 5, 296, 248
   ```

The map uses 51 × 29 cells, a zero origin and 16 units per 16-pixel cell.
LDtk stores the enemy pivot in pixels, so its coordinates carry over directly.
Use `z` as screen Y. LDtk stores patrol points as zero-based cells. Tua takes
the center of each cell, so (18, 15) becomes ((18 + 0.5) × 16, (15 + 0.5) × 16)
or (296, 248). Each enemy has its own list, including the two with just one point.

## What else gets imported?

| LDtk source | Generated Tua data |
| --- | --- |
| `PlayerStart` | `level.placed.player[1]` has `x = 72`, `z = 368` and `numbers.life = 3`. |
| `Teleporter.destination` | Each portal’s `refs.destination` is the other portal’s `id`. The game looks it up by ID so array order doesn't matter. |
| `Chest` and `Item` | `level.placed.chest` contains two placements and `level.placed.item` contains one. |
| `Collisions` IntGrid value 1 | The `cover` rule puts one point inside each of 1,069 wall cells. The renderer rounds down to the cell boundary with `math.floor(wall.x / cell) * cell` and the same calculation for `z`. |

Open `src/generated/entities/level-info.txt` to check the counts. The LÖVE
code draws the markers and lines. This inspector shows the map without
simulating movement or physics.

## Follow a tile

The same `Collisions` layer supplies two kinds of data. The built-in level
importer reads the IntGrid values for the Tab view. A second pipeline runs
[import_tiles.py](tools/import_tiles.py) to read the `autoLayerTiles` that
LDtk saved for `Bg` and `Collisions`. It copies the two PNGs and writes
`src/generated/tiles/layers.tua`.

```tua
local layers = require("generated.tiles.layers")
local tile = layers.walls.tiles[1]
print(tile.u, tile.v) -- 0, 112 in the foreground PNG
print(tile.x, tile.y) -- 16, 32 in the level
```

In [main.tua](src/main.tua), `makeBatch` selects a 16 × 16 region of the
PNG with a LÖVE quad, applies the flip bits around the tile center and adds
it to a sprite batch. The game draws the 410 background tiles at 20% opacity,
then the 1,397 foreground tiles in LDtk's draw order. Several tiles can
overlap one wall cell.

## Try an edit

Select the PlayerStart instance in LDtk, change its `life` from 3 to 6, and save.
Run `tua build` and restart `love build`. Hover over the player to see
`numbers.life = 6`. Edit the map or manifest to make changes that survive a
rebuild. See the [level authoring guide](../../../docs/level-authoring.md)
for more mapping options. To test the tiles, paint a wall in `Collisions`,
save in LDtk so it regenerates the auto-tiles, then rebuild and compare
both views with Tab.

## Verify the bundled map

From the repository root, run the replay against the unedited sample.
Choose a fresh output directory each time. The three frames show the
artwork, the collision grid and the restored artwork.

```sh
python3 scripts/love_replay.py --project examples/love/ldtk-entities \
  --tua target/debug/tua --love love --frames 3 --capture \
  --scenario examples/love/ldtk-entities/tests/replay.lua --output /tmp/ldtk-entities
```

## Credits

The project includes [LDtk’s Entities sample](https://github.com/deepnight/ldtk/tree/master/app/extraFiles/samples)
from LDtk 1.5.3 with the [LDtk MIT notice](maps/LICENSE.txt). The two
[atlas files](maps/atlas) are the versions distributed with that sample,
including LDtk's extended foreground. Kronbits released the original
[Inca Game Assets](https://kronbits.itch.io/inca-game-assets) under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
