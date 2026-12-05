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

The built-in `level` importer takes one version 1 JSON manifest and emits a typed
`level.tua` module. It works in plain Lua and 2D projects with Scene3D disabled.

```toml
[[asset_pipelines]]
name = "lane"
builtin = "level"
inputs = ["maps/lane.json"]
output = "src/generated/lane"
```

```json
{
  "version": 1, "width": 2, "height": 1,
  "origin": { "x": -3, "z": 11 }, "unitsPerCell": 2,
  "markers": [{ "id": "oak-01", "prefab": "oak", "column": 1, "row": 0 }],
  "cornerHeights": [[0, 0, 0], [0, 1, 0]]
}
```

The origin is the upper-left corner. Columns advance along +X and rows along +Z.
Coordinates are zero-based. Each cell is square. Marker IDs are unique within a
level. IDs and prefab keys accept ASCII letters, digits, and `_ - . :`.
The height array contains one world-space Y per grid corner in row-major order.

```lua
local lane = require("generated.lane.level")
local oak = lane:placements("oak")[1] -- id = "oak-01", x = 0, z = 12
local hill = lane:corner(1, 1) -- x = -1, y = 1, z = 13
```

Placement groups preserve the order of their markers in the manifest. Treat the
returned group as read-only. An unknown prefab yields an empty group. Corner
queries include the far boundary and reject fractional or out-of-bounds indices.

### Paint props and scatter cover

Declare the JSON manifest and each referenced image in the level pipeline’s
`inputs`. Layer paths in JSON are relative to the manifest. A 2 × 1 example:

```json
{
  "version": 1, "width": 2, "height": 1,
  "origin": { "x": -1, "z": 2 }, "unitsPerCell": 2, "seed": 73,
  "props": { "source": "props.png", "palette": { "#156B37": { "prefab": "oak" } } },
  "cover": { "source": "cover.png", "palette": { "#F5BB42": { "prefab": "wheat", "count": 3 } } },
  "heightMap": { "source": "height.pgm", "min": -1, "max": 9 }
}
```

Use a one-pixel pencil with antialiasing disabled. Each PNG has one pixel per
cell. Transparent pixels are empty. Opaque pixels must match an exact palette
color. A partially transparent or unknown marker reports its file, zero-based
column and row, and RGBA. The generated `palette.txt` lists colors, names and
placements per cell. Use either inline markers or a painted props layer.

Props occupy cell centers. Cover scatters the specified count inside each
painted cell using the level seed, layer and cell coordinates. Erasing another
cell leaves these positions and IDs intact. Moving a prop pixel gives it the
destination cell’s ID. Regenerate the scatter pattern by changing `seed`.

Height is optional. An absent height source gives zero at each valid corner.
Choose inline heights or a P2/P5 PGM with (width + 1) × (height + 1) samples.
The importer maps zero to `min` and the file’s maximum sample value to `max`.

### Import an LDtk level

Add the LDtk project and external levels to the same pipeline inputs as the
manifest, for example `["native.json", "lane.ldtk", "levels/*.ldtkl"]`. For
embedded levels, omit the external file pattern. Paths in the manifest are
relative to that manifest. LDtk’s `externalRelPath` is relative to the project
file. Saving a declared external file changes the level cache key.

```json
{
  "version": 1, "width": 3, "height": 2,
  "origin": { "x": -3, "z": 11 }, "unitsPerCell": 2, "seed": 73,
  "ldtk": {
    "source": "lane.ldtk", "level": "Lane",
    "entities": {
      "layer": "Objects",
      "prefabs": { "Windmill": { "prefab": "mill", "heading": "Heading", "points": "Bends" } }
    },
    "cover": { "layer": "Crops", "values": { "1": { "prefab": "wheat", "count": 3 } } }
  }
}
```

This adapter reads LDtk JSON version 1.5.3. Select one uniquely named level.
Each selected layer uses the manifest grid dimensions, with one LDtk grid cell
per authored cell. Unmapped entities and IntGrid values are skipped. Set either
mapping independently to combine LDtk entities with PNG cover or PGM heights.
LDtk entity prefabs can share a level with painted props or explicit markers.
Assign each prop prefab to one source. For example, paint oak and ash while
placing windmills in LDtk. The importer rejects a prefab claimed by both.
The generated `level-info.txt` lists grid scale and orientation, mapped sources,
the paint legend, placement counts and path lengths after a successful build.

`level:placements("mill")` gives each entity’s LDtk instance IID and its pivot
position in world X/Z. LDtk’s `px` already locates the pivot. Tua adds the
layer’s total pixel offset once and treats the selected level as local to the
manifest origin. A mapped numeric degree field becomes `placement.headingDegrees`.
A mapped `Array<Point>` becomes `placement.points`, an ordered array of world
X/Z positions at grid-cell centers. Both fields are optional. IntGrid cover uses
the same cell seed and scatter rule as painted cover, with the layer offset
applied to each placement. This version imports semantic data only.

### Follow an authored route

Add a `paths` section to the manifest’s `ldtk` mapping. It can share a level
with PNG props and cover. This example reads the single `MainRoad` instance
on the `Routes` entity layer:

```json
"paths": {
  "layer": "Routes",
  "definitions": { "MainRoad": { "name": "main-road", "points": "Waypoints" } }
}
```

The path begins at the first entry in the LDtk `Array<Point>` field and ends
at the last. The entity pivot serves as an editor handle. A bake skips consecutive
duplicate points and requires two distinct points. Each segment stores its
horizontal length in world units and a unit tangent.

```lua
local road = level:path("main-road")
distance = math.min(road.length, distance + speed * dt)
local position, tangent = road:sampleDistance(distance)
local elevation = terrain:surface(position.x, position.z)
```

Sampling clamps to either endpoint. At a bend it returns the outgoing tangent,
and at the final endpoint it returns the last segment’s tangent. In a +Z-forward
world, offsetting by `(tangent.z, -tangent.x) * width` moves to the right of
travel. Games can project the result onto their terrain and use the same distance
for fixed-speed movement, roadside spacing, or breaks in a fence.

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
