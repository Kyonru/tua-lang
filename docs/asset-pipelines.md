---
icon: lucide/package
---

# Asset Pipelines

Tua can run opt-in external asset importers before `check`, `build`, and
`watch`. Importers remain standalone tools; Tua provides content-addressed
caching, safe generated-output ownership, structured diagnostics, and normal
type checking for generated `.tua` and `.d.tua` modules.

Use a pipeline when source assets need deterministic conversion before the game
can consume them—for example Tiled or LDtk maps, Aseprite metadata, dialogue
databases, or a custom level format.

For a game with painted props, terrain heights or LDtk waypoints, start with
[Authored level coordinates](#authored-level-coordinates). Its runnable harbor
example goes from source maps to world positions and a distance-sampled path.

## Configure A Pipeline

Each `[[asset_pipelines]]` entry owns one generated directory below the
configured `source` root:

```toml title="tua.toml"
[[asset_pipelines]]
name = "world-maps"
inputs = [
  "maps/**/*.ldtk",
  "tools/import_maps.py",
]
command = ["python3", "tools/import_maps.py"]
output = "src/generated/world-maps"
version = "1"
timeout_ms = 60000
max_manifest_bytes = 1048576
max_stderr_bytes = 65536
```

| Field | Meaning |
| --- | --- |
| `name` | Stable cache identity. Use letters, digits, `.`, `-`, or `_`. |
| `inputs` | Project-relative files, directories, or `*`, `?`, and `**` globs. Every matched file contributes to the cache key. |
| `command` | Executable followed by arguments. Tua invokes it from the project root. |
| `builtin` | Built-in importer name. Use `audio-analysis` for audio metadata or `pgm` for a baked graymap. |
| `output` | Dedicated generated directory strictly below `source`. Pipeline outputs are materialized here. |
| `version` | Optional importer/schema version. Change it when behavior changes without a corresponding input-file change. |
| `timeout_ms` | External importer deadline in milliseconds. Defaults to `60000`; the hard maximum is one hour. |
| `max_manifest_bytes` | Maximum manifest size. Defaults to 1 MiB; the hard maximum is 16 MiB. |
| `max_stderr_bytes` | Maximum failed-importer stderr retained in diagnostics. Defaults to 64 KiB; the hard maximum is 1 MiB. Set to `0` to discard stderr. |
| `options` | Built-in importer scalar options; included in the content cache key. |

Exactly one of `command` and `builtin` is required. See
[Audio Systems](audio.md#cached-audio-analysis) for the `audio-analysis`
outputs and options.

Include the importer script or executable in `inputs`. Tua hashes a relative
first command executable when it is a file, but it cannot hash an interpreter
or executable found through `PATH`. Listing scripts in `inputs` makes tool
changes invalidate the cache consistently.

Pipeline output directories may not overlap. Tua also refuses path traversal,
symbolic-link output paths, duplicate manifest outputs, missing declared files,
and replacement of a source file the pipeline does not already own.

## Authored level coordinates

Use `builtin = "level"` to turn painted maps and LDtk entities into a typed
module your game can load. It supplies world positions, stable placement IDs,
height samples and distance along paths. Your game chooses the sprites, meshes,
collision shapes and other behavior for each prefab key. The module also runs
in plain Lua with Scene3D disabled.

The repository includes a complete 3 × 2 level in `examples/authored-level/`. A painted post and reeds share the map with a beacon placed in LDtk.
A boat can follow the channel through the beacon’s ordered waypoints. To run
the example from the repository root, use a checkout containing
`examples/authored-level` (commit `d496602e` or later on `experiment/scene3d`)
and put its release compiler and Lua on your path. To build and select that
compiler in a POSIX shell, run `cargo build --release -p tua-cli` followed by
`export PATH="$PWD/target/release:$PATH"` from the repository root:

```sh
cd examples/authored-level
tua build
(cd build && lua main.lua)
```

The expected output is `Harbor level checks passed`.

### Configure the inputs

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

The required fields are `version` (currently 1), positive integer `width` and
`height` in cells, an `origin` with numeric `x` and `z`, and a positive
`unitsPerCell`. Each cell is square. The remaining fields select sources.
The optional unsigned 32-bit `seed` defaults to zero.

### Paint props and scatter cover

| Source | How to author it | Identity and result |
| --- | --- | --- |
| `props` PNG | One pixel per cell. Each palette color maps to one prefab. | One placement at the cell center. Its ID is `props:column:row`. Moving the pixel changes the ID. |
| `markers` array | Supply `id`, `prefab`, `column` and `row` per marker as an alternative to painted props. | The supplied ID follows the marker when you edit its cell. |
| `cover` PNG | Map each palette color to a prefab and optional positive integer `count` (default 1). | The bake scatters that many placements in the cell. IDs are `cover:column:row:index`, starting at index 0. |
| `heightMap` | Supply a P2 (ASCII) or P5 (binary) PGM, plus numeric world heights `min` and `max`. | One Y sample per **corner**, so the image is one column wider and one row taller than the cell grid. |
| `cornerHeights` | Provide the corner samples directly as rows of world-space Y values, as an alternative to PGM. | The outer row and column are queryable. Omitting both height sources gives Y = 0 at every corner. |

Paint at native resolution with a one-pixel pencil, opaque exact RGB colors
and antialiasing off. Alpha zero is empty. The importer reports the file,
zero-based pixel coordinates and RGBA for an unknown color or partial alpha.
Cover offsets depend on the seed, cell and item index. Editing one cell
preserves positions and IDs elsewhere. Changing the seed changes the offsets.

### Import an LDtk level

The adapter reads LDtk JSON **1.5.3**. Select one uniquely named level. Mapped
layers must match the manifest’s cell dimensions and the level’s pixel extent.

- **Entities.** In `entities.prefabs`, keys are LDtk definition names and
  `prefab` is the key your game queries. The instance IID becomes the placement
  ID. Moving the existing instance preserves it. Optional `heading` names an
  Int or Float field in degrees. Optional `points` names an `Array<Point>`
  field. The importer returns points in field order.
- **Cover.** To use IntGrid instead of a cover PNG, configure `ldtk.cover.layer`
  and `ldtk.cover.values`. Each positive IntGrid value maps to a prefab and
  optional count just like a cover palette entry. Unmapped values and unmapped
  entity definitions are skipped.
- **Ownership.** Choose painted props or inline markers. Either may coexist
  with LDtk entities when their prop prefab keys are disjoint. Choose one
  cover source and one height source per level. Every placement ID must be
  unique across the level. IDs and prefab keys may use ASCII letters, digits,
  underscores, hyphens, periods and colons.
- **Paths.** Each entry in `paths.definitions` must match exactly one entity
  of that definition on the named Entities layer. Its `points` field is an
  `Array<Point>`. Its `name` is the unique runtime path key. The path starts
  at the first waypoint. The beacon pivot independently positions the beacon.

### Work through the harbor coordinates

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

### Follow an authored route

The generated module exposes `version`, `width`, `height`, `origin`,
`unitsPerCell`, and these methods. In the table, **XZ** denotes a record with
numeric `x` and `z` fields.

| Call | Result | Boundary behavior |
| --- | --- | --- |
| `level:placements(prefab: string)` | Array of records with `id: string`, `x: number`, `z: number`, optional numeric `headingDegrees` and optional array of XZ `points`. | An unknown prefab yields an empty array. Treat the shared records and arrays as read-only. Use the ID to persist game state. |
| `level:corner(column: number, row: number)` | A record with numeric `x`, `y` and `z`. | Accepts integer columns 0 through width and rows 0 through height, inclusive. Invalid indices raise an error. |
| `level:path(name: string)` | Path with numeric `length` in horizontal world units and a `sampleDistance` method. | An unknown name raises an error. Consecutive duplicate waypoints collapse during baking. At least two distinct points must remain. |
| `path:sampleDistance(distance: number)` | Two XZ records, position followed by unit tangent. | Clamps to the endpoints. An exact interior bend uses the outgoing tangent. The final endpoint uses the last segment’s tangent. |

This is the harbor’s complete `src/main.tua`. At distance 5, the boat is one
unit past the bend and heading along +Z. For constant horizontal speed, advance
distance by speed in world units per second times elapsed seconds.

```tua
local harbor = require("generated.harbor.level")

local post = harbor:placements("post")[1]
assert(post.id == "props:2:1" and post.x == 2 and post.z == 14)
assert(#harbor:placements("reed") == 3)

local beacon = harbor:placements("beacon")[1]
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

### Inspect the bake

After a successful build, open `src/generated/harbor/level-info.txt`. It lists
grid scale and axes, mapped sources and LDtk layers, the PNG palette, placement
counts by prefab and point counts and lengths by path. For the harbor, expect
**5 placements** (1 beacon, 1 post, 3 reeds) and **channel: 3 points, 6.00
world units**. Waypoints do not count as placed objects. With a paint legend,
the importer also writes `palette.txt`. Edit the source maps or manifest and
rebuild. A rejected edit reports the error and preserves the last good bake.

For failed edits and unexpected rebuilds, see [Troubleshoot a level edit](level-troubleshooting.md).

## Portable graymaps

For a shipped heightmap or mask, configure one source file per pipeline. Keep the original outside the production source tree so only the generated samples ship.

```toml
[[asset_pipelines]]
name = "terrain"
builtin = "pgm"
inputs = ["maps/terrain.pgm"]
output = "src/generated/terrain"
```

```tua
local map = require("generated.terrain.map")
local elevation = map:get(3, 5) / map.maxValue * 1.6
```

The importer validates and decodes one plain (P2) or binary (P5) image at build time. The cached output is a self-contained Lua module of integer samples. A sample lookup reads its array directly. The map is included when this pipeline is configured, and it loads when required.

For user-supplied maps, call `local map = PGM.decode(bytes)` once after reading the file in binary mode. Plain Lua can use `require("tuapgm").decode(bytes)`. The runtime decoder is bundled only when referenced. Test-only references belong in the configured test root.

Both paths expose `width`, `height`, `maxValue` and `map:get(column, row)`. Coordinates are zero-based, starting at the top left. Samples retain their integer value through 65535, including big-endian 16-bit P5. Invalid headers, out-of-range values, truncated images, trailing raster data and invalid coordinates raise errors. World scaling and orientation belong to the consumer.

## Static Scene3D models

Select the `scene3d-model` importer for embedded GLB, external-resource glTF 2.0, or OBJ with a diffuse MTL texture. The build host needs Python 3.9 or newer. Players need the packaged game and LÖVE. The CLI embeds the importer and includes its source in the cache key.

```toml
[[asset_pipelines]]
name = "crate"
builtin = "scene3d-model"
inputs = ["models/crate.gltf", "models/crate.bin", "models/latch.png"]
output = "src/generated/crate"
options = { source = "models/crate.gltf" }
```

Import the generated module with a literal `require("generated.crate.model")` or a Tua value import. To select among models at runtime, put these literal imports in a table and choose by key. When the last reference disappears from the project sources, the build omits that model and its textures. A 2D-only package also omits the Scene3D runtime, even with a model pipeline configured. Generated authoring files remain available under the source directory.

Declare each external buffer, texture and MTL file in `inputs`, individually or with a glob. Changes to these files invalidate the conversion. For an embedded GLB, the model file alone suffices. The OBJ profile accepts planar convex faces with position, UV and normal indices, including relative indices. Triangulate concave faces before export. Specify `unit_scale` in world units per source unit and `up_axis = "Z"` for Z-up OBJ. The defaults are one and Y.

```lua
local crate = require("generated.crate.model").load()
world:draw(camera, "solid", function(frame)
  crate:draw(frame, { position = { x = 2, y = 0, z = 4 }, yaw = math.pi / 2 })
end)
-- After the final draw of every instance:
crate:release()
```

The importer bakes the selected scene's node transforms into local vertices, preserving the scene origin as its pivot. The preview supports unlit base-color PNG/JPEG textures, UV set zero, float positions, normals and UVs, and opaque or fixed 0.5 alpha-cutout materials. Author separate colliders for walkable props. The standalone `examples/scene3d-model` project places two copies of one feet-pivot crate. [Scene3D drawing](scene3d.md)

### Fit a static visual to its collider

Pass the same box specification to the world and the model to keep picking, foot height and the visible prop aligned when the source mesh changes.

```lua
local box = {
  center = { x = 2, y = 1, z = 4 },
  size = { x = 3, y = 2, z = 1 },
  yaw = math.pi / 2,
  visible = false,
}
local collider = world:addBox(box)
local pose = crate:fitBox(box)
-- Inside the draw callback:
crate:draw(frame, pose)
```

`fitBox` returns a pose you can reuse across frames. It stretches each model axis to the corresponding full box dimension, then accounts for the authored pivot and the box rotation around its center. The optional box scale multiplies its dimensions as in `addBox`. Compute a new pose when the box changes. Use `crate:bounds()` for a fresh copy of the model-space minimum and maximum across indexed triangles in all parts. For a flat model, pass zero for its flat dimension to fit the other two axes.

## Animated Scene3D models

For GLB or glTF, add `animation = true` next to `source` in the pipeline options. This preserves node hierarchy, bind pose, up to four joint weights per vertex and named translation, rotation and scale clips. STEP holds each key. LINEAR interpolates vectors and follows the shortest rotation arc. The importer reports unsupported cubic interpolation, morph targets and extra weight sets at build time. Static imports reject animated assets so a missing option is visible.

```lua
local rig = require("generated.rig.model").load()
local actor = rig:instance()
actor:play("reach", false)  -- play once, hold the final pose
-- In the simulation update:
actor:update(dt)
-- Inside world:draw, for each camera:
actor:draw(frame, pose)
```

Use `rig:clipNames()` for a fresh list of names in imported order and `rig:clipDuration(name)` for seconds. An unknown clip returns nil from the duration query. `actor:playbackState()` reads the current player state without allocating a table. It reports `idle` before a clip is selected, `playing` while its clock is active, `finished` while holding the stopped endpoint of a one-shot, and `paused` at other stopped positions. Seeking back from a finished pose leaves it paused until resumed.

Each instance owns its clock. Use `play(name)` to restart and loop, `pause()` and `resume()` to preserve time, and `seek(seconds)` to sample a clip directly. Rigid parts reuse static mesh buffers. Skinned parts deform on the CPU at simulation updates and upload when the submitted pose changes. Distinct characters share source geometry and textures, but animating more vertices or switching between many posed instances costs CPU and upload time. Release the shared model after all instances finish drawing. The runnable `examples/scene3d-animation` project plays a hinge and a weighted joint on two instances of one model on a deck. In `examples/scene3d-actors`, two pixel-art zombies share one skeletal mesh. Space restarts the attack and P pauses or resumes only the attacker. The walker continues its own loop.

## FBX conversion preview

FBX conversion runs on the build host. A project that opts in needs Node.js 20 or newer and a local npm installation of `three@0.185.1`. Use `npm install --save-dev --save-exact three@0.185.1` once and use the resulting lockfile with `npm ci` on other build machines. Neither Node.js nor Three.js is distributed with the game.

```toml
[[asset_pipelines]]
name = "actor"
builtin = "scene3d-model"
inputs = ["models/actor.fbx", "models/skin.png", "package-lock.json"]
output = "src/generated/actor"
options = { source = "models/actor.fbx", fbx = "three-0.185.1", animation = true }
```

Omit `animation` for static props. The adapter reads FBX source units, preserves the feet pivot and parent transforms, normalizes into world meters, and converts diffuse PNG/JPEG textures to the same model representation as glTF. List external textures under their source filenames. Embedded textures need no sidecar. The selected profile uses diffuse color and texture, Y-up or conventional Z-up authoring, ordinary TRS hierarchy and the converter's sampled animation tracks. Layered textures, texture transforms, morph animation and advanced FBX shading are outside the qualified profile. Treat curve interpolation, complex constraints and exporter-specific rig conventions as asset-specific until compared against the authored motion.

Run `python3 scripts/check-scene3d-models.py --tua target/release/tua --fbx-dependencies /path/to/node_modules` from the framework checkout to check the pinned converter. The qualification fixtures contain their own package manifest and lockfile. The check compares packaged triangles, normals, UVs and texture bytes, exercises a texture-only rebuild, then checks the same weighted hand and hinge positions in GLB and FBX.

## Importer Environment

Tua starts the command with these environment variables:

| Variable | Value |
| --- | --- |
| `TUA_ASSET_PIPELINE_NAME` | Configured pipeline name. |
| `TUA_ASSET_PIPELINE_PROJECT_ROOT` | Absolute project root. |
| `TUA_ASSET_PIPELINE_INPUTS` | JSON array of sorted absolute input paths. |
| `TUA_ASSET_PIPELINE_OUTPUT_DIR` | Staging directory where the importer must write generated files. |
| `TUA_ASSET_PIPELINE_MANIFEST` | Path where the importer must write its JSON manifest. |
| `TUA_ASSET_PIPELINE_CACHE_KEY` | Deterministic content key for this invocation. |

Arguments can also use `{project}`, `{output}`, `{manifest}`, and `{cache_key}`.
An argument that is exactly `{inputs}` expands to one argument per input file:

```toml
command = [
  "tools/import-world",
  "--output", "{output}",
  "--manifest", "{manifest}",
  "{inputs}",
]
```

Environment variables are the more robust interface when an importer needs all
of the metadata.

## Manifest Protocol

The importer must write UTF-8 JSON using manifest version 1:

```json
{
  "version": 1,
  "outputs": [
    "rooms.tua",
    "types.d.tua",
    "images/player.png"
  ],
  "diagnostics": [
    {
      "severity": "warning",
      "message": "animation marker has no matching frame",
      "path": "maps/world.ldtk",
      "line": 1,
      "column": 1
    }
  ]
}
```

Every entry in `outputs` is relative to `TUA_ASSET_PIPELINE_OUTPUT_DIR`. It must
name a regular file written during that invocation. Tua copies those files to
the configured pipeline `output` directory only after validating the complete
manifest.

Diagnostic fields are:

- `severity`: `error`, `warning`, `info`, or `hint`;
- `message`: required user-facing text;
- `path`: optional project-relative source asset;
- `line` and `column`: optional one-based positions, defaulting to 1;
- `end_line` and `end_column`: optional one-based range end;
- `code`: optional numeric Tua diagnostic code; otherwise Tua uses `TL2011`.

Importer diagnostics retain their asset path and range in CLI output. A
non-zero importer exit is always an error; Tua also includes manifest
diagnostics if the failed importer managed to write a valid, size-bounded
manifest. Standard output is discarded. Standard error is drained without an
unbounded memory capture, and diagnostics mark it when only a prefix was kept.

## Typed Generated Modules

Generated source joins the normal project source tree before discovery and
analysis. The importer does not need a special type protocol beyond emitting
valid Tua:

```tua title="generated/types.d.tua"
export type Room = {
  name: string,
  spawnX: number,
  spawnY: number,
}
```

```tua title="src/world.tua"
import type { Room } from "./generated/world-maps/types"

local function enter(room: Room)
end
```

Declaration-only `.d.tua` files are checked and indexed but produce no Lua.
Generated runtime `.tua`, ordinary `.lua`, images, audio, and other declared
files continue through the regular build pipeline. This keeps importer-specific
schema logic outside the compiler while preserving completion, hover,
navigation, and type checking in game code.

## Cache Behavior

Cache entries live under:

```text
.tua/cache/asset-pipelines/<pipeline-name>/<content-key>/
```

The key includes the pipeline protocol, name, configured version, output,
command arguments, sorted input paths, and every input file's bytes. A relative
first command executable is also hashed when it exists as a file.

On a cache hit, Tua validates the manifest and every cached output before
materializing them. Corrupt or incomplete entries are discarded and rebuilt.
When a new manifest removes a previously owned output, Tua removes that stale
materialized file. Old content-key directories are retained so switching input
versions can reuse them; cache garbage collection is intentionally left to the
user or CI environment for now.

Do not commit `.tua/cache`. Generated source directories may be ignored or
committed according to the project's reproducibility policy, but Tua will not
overwrite a different, unowned file already present there.

## Command Behavior

- `tua check` runs or restores pipelines before checking generated modules.
- `tua build` runs or restores pipelines before discovery, checking, and
  emission.
- `tua watch` watches pipeline input roots in addition to source and declaration
  roots. An input content change reruns the pipeline and starts a fresh warm
  build session over the new generated files.
- `tua lint` does not execute external tools.
- The language server does not execute external commands. It indexes generated
  files materialized by `check`, `build`, or `watch`, and editor file watching
  observes subsequent changes.

## Security And Reproducibility

An asset pipeline command is arbitrary local code with the same permissions as
Tua. Only enable commands from a project you trust. Tua constrains where declared
outputs are materialized and terminates an external importer at its configured
deadline, but it cannot sandbox the importer process itself or reliably
terminate child processes that detach from it.

For deterministic builds:

1. pin the importer or interpreter version in the development environment;
2. include importer scripts, schemas, and configuration files in `inputs`;
3. avoid timestamps and machine-specific absolute paths in generated content;
4. sort source records before writing outputs and diagnostics;
5. bump the pipeline `version` when hidden behavior or protocol assumptions
   change.
