# Authored harbor level

This plain Lua target loads a 3 × 2 harbor from PNG props and cover, PGM bed
heights and an embedded LDtk 1.5.3 level. From this directory run `tua build`,
then `(cd build && lua main.lua)`. A successful run prints
`Harbor level checks passed`.

Inspect `src/generated/harbor/level-info.txt` for the five placements and the
six-unit channel. The [level-authoring reference](../../docs/asset-pipelines.md#authored-level-coordinates)
walks through the pixel, pivot, waypoint and height calculations used in
[src/main.tua](src/main.tua).
