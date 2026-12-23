---
icon: lucide/life-buoy
---

# Troubleshoot a level edit

Save the authoring file, then run `tua build --build-report` from the directory
containing the game's `tua.toml`. On success, inspect the generated
`level-info.txt` for the change you intended. On failure, the previous report
and playable build can still be present. Check the new command's exit status
before using either as evidence that the edit worked.

The harbor diagnostic excerpts come from the `examples/love/authored-level` harbor.
They all have code `TL2011` and identify the `harbor` pipeline and its JSON
manifest. The excerpts omit the common prefix and temporary directory.

## Find the reported error

### A painted pixel has an unexpected color

`maps/props.png: pixel (2, 1) unexpected RGBA (149, 101, 66, 255)` or `unexpected RGBA (149, 101, 65, 128)`

In `maps/props.png`, repaint column 2, row 1 with a one-pixel pencil at 100% opacity, antialiasing off. The post rule in `maps/harbor.json` expects **#956541**, RGBA **(149, 101, 65, 255)**. The first edit missed blue by one. The second used partial alpha.

**Verify the repair.** Rebuild. The report lists `post: 1`, and the post is back at world (2, 14).

### An external LDtk level is missing from the inputs

`declare "levels/Harbor.ldtkl" in pipeline inputs`

In `tua.toml`, keep `maps/harbor.ldtk` and add `"maps/levels/*.ldtkl"` to the same pipeline's `inputs`. The external file already existed beside the project in its `levels/` subdirectory. LDtk resolves the saved reference relative to its project, while Tua input patterns start at the game root.

**Verify the repair.** Rebuild. The external version produces the same five placements and six-unit channel as the embedded harbor.

### Two sources own the same prefab

`harbor.ldtk [Harbor] Objects: multiple prop sources for prefab "post"`

In `maps/harbor.json`, the painted props palette owns `post`. Restore `ldtk.entities.prefabs.Beacon.prefab` to `"beacon"`. In your own game, give each prop key one source.

**Verify the repair.** Rebuild. Look for both `beacon: 1` and `post: 1` in the report.

### A route has too few distinct points

`maps/harbor.ldtk [Harbor]: Objects: a6a714ff-ba70-5c08-866c-078e778fc8ea.Bends: path needs two distinct points`

In LDtk, open **Harbor → Objects**, select the Beacon instance with that IID and edit its **Bends** field. Two copies of the same point collapse to one. Restore the ordered cells (0, 0), (2, 0), (2, 1) and save.

**Verify the repair.** Rebuild. Look for `Path channel: 3 points, 6.00 world units`.

For each repaired harbor, running `(cd build && lua main.lua)` from the project
root checks the actual baked coordinates and path and prints
`Harbor level checks passed`. Restoring the exact previous source bytes may
already yield a successful fully cached build.

### A switch has a broken link

In [Night Shift](levels/prefabs.md), a message ending in
`.Door: expected an EntityRef to a mapped entity in this layer` identifies
the switch by its IID. Open the **Door** field in LDtk and select a gate
from **Depot → Objects**. Check that the target definition has a rule in
`maps/depot.json`. Save and rebuild. A deleted gate and a new gate at the
same position have different identities.

## Why did the second build compile again?

Tua resolves the asset pipelines before probing the whole-build cache. The
`asset pipelines: … ms wall` line measures time. The later `cache hit` or
`cache miss` message describes the **whole build**. Three consecutive
`tua build --build-report` runs in a clean harbor produced:

| Run | Level import | Whole build |
| --- | --- | --- |
| First | Created the harbor cache entry and published the generated files. | `built 4 file(s)` and `cache not saved: inputs/outputs changed during build`. Creating the output tree changed the snapshot. |
| Second, unchanged | Reused the same level entry. | `built 4 file(s)` and `cache saved`. Tua checked the now-existing output tree, which participates in module resolution. |
| Third, unchanged | Reused the same level entry. | `cache hit` and `up to date (4 cached file(s))`. |

To check level reuse separately, compare the content-key directory and the
modification times of its `manifest.json` and `fingerprints.json` before and
after an unchanged build. In this fixture the same entries and timestamps
survived both reruns under `.tua/cache/asset-pipelines/harbor/<content-key>/`.
The neighboring `materialized.json` tracks published outputs and can be
rewritten on a hit. For another project, replace `harbor` in the cache path with the
`name` from its level pipeline in `tua.toml`.

See the [level-authoring reference](level-authoring.md#convert-map-coordinates-to-world-positions)
for the full input and coordinate contract.
