---
icon: lucide/package
---

# Asset Pipelines

Tua can run opt-in external asset importers before `check`, `build`, and
`watch`. Importers remain standalone tools; Tua provides content-addressed
caching, safe generated-output ownership, structured diagnostics, and normal
type checking for generated standard Luau `.tua`, `.luau` and declaration modules.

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

The [level-authoring guide](level-authoring.md) walks through the level import
pipeline using a small harbor. Start there to paint prefab placements, import
LDtk paths and query the generated module. For the exact pixel, cell and
waypoint conventions, see [map coordinates to world positions](level-authoring.md#convert-map-coordinates-to-world-positions).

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

Select the `scene3d-model` importer for GLB or glTF 2.0 with embedded or external textures, or OBJ with a diffuse MTL texture. The build host needs Python 3.9 or newer. Players need the packaged game and LÖVE. The CLI embeds the importer and includes its source in the cache key.

```toml
[[asset_pipelines]]
name = "crate"
builtin = "scene3d-model"
inputs = ["models/crate.gltf", "models/crate.bin", "models/latch.png"]
output = "src/generated/crate"
options = { source = "models/crate.gltf" }
```

Import the generated module with a literal `require("generated.crate.model")`. To select among models at runtime, put these literal imports in a table and choose by key. When the last reference disappears from the project sources, the build omits that model and its textures. A 2D-only package also omits the Scene3D runtime, even with a model pipeline configured. Generated authoring files remain available under the source directory.

Declare each external buffer, texture and MTL file in `inputs`, individually or with a glob. Changes to these files invalidate the conversion. For an embedded GLB, the model file alone suffices. The OBJ profile accepts planar convex faces with position, UV and normal indices, including relative indices. Triangulate concave faces before export. Specify `unit_scale` in world units per source unit and `up_axis = "Z"` for Z-up OBJ. The defaults are one and Y.

```lua
local crate = require("generated.crate.model").load()
world:draw(camera, "solid", function(frame)
  crate:draw(frame, { position = { x = 2, y = 0, z = 4 }, yaw = math.pi / 2 })
end)
-- After the final draw of every instance:
crate:release()
```

The importer bakes the selected scene's node transforms into local vertices, preserving the scene origin as its pivot. The preview supports unlit base-color PNG/JPEG textures, UV set zero, float positions, normals and UVs, and opaque or fixed 0.5 alpha-cutout materials. Optional identity `KHR_texture_transform` declarations on base-color textures are accepted. Bake UV offsets, rotation or scaling into `TEXCOORD_0` before export. Author separate colliders for walkable props. The standalone `examples/scene3d-model` project places two copies of one feet-pivot crate. [Scene3D drawing](scene3d.md)

For large static meshes, set `packed = true` in the pipeline options. The importer emits a versioned loader descriptor, little-endian vertex buffers and zero-based 16- or 32-bit triangle indices. Load one model and call its draw method for each instance. Instances can use different poses and ramp materials while sharing GPU geometry.

Pass an optional third argument to `model:draw(frame, pose, material)` for ramp lighting. A material such as `{ ramp = paletteImage, lightDirection = { x = 0, y = 1, z = 0 } }` multiplies the base texture by a lookup color. The horizontal coordinate is the normal’s dot product with the world-space light direction, remapped from −1…1 to 0…1. The vertical coordinate uses the view direction in the same way. A single-row texture gives diffuse shading, and additional rows can express rim colors. The shader evaluates both coordinates per pixel for the active camera. Set `lightDirection = "camera"` for a headlight. Perspective cameras illuminate each surface from the eye position. Orthographic cameras use the parallel viewing direction. Both use constant intensity without distance falloff.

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
analysis. An adopted project importer emits standard Luau source in either
typed suffix. For declarations that do not need runtime Lua, expose a
source-owned type record and use an erased type-only require:

```luau title="generated/types.d.luau"
export type Room = {
  name: string,
  spawnX: number,
  spawnY: number,
}
type TypeExports = { Room: Room }

local function declaration(): TypeExports
  error("analysis-only declaration")
end

return declaration()
```

```tua title="src/world.tua"
type Types = typeof(require("./generated/world-maps/types"))
type Room = index<Types, "Room">

local function enter(room: Room)
end
```

Declaration-only `.d.luau` and `.d.tua` files are checked and indexed but
produce no Lua. The require inside `typeof` is erased and never executes the
declaration module. Generated runtime typed files, ordinary `.lua`, images,
audio, and other declared files continue through the regular build pipeline.
This keeps importer-specific schema logic outside the compiler while
preserving completion, hover, navigation and type checking in game code.

## Cache Behavior

Cache entries live under:

```text
.tua/cache/asset-pipelines/<pipeline-name>/<content-key>/
```

The key includes the pipeline protocol, name, configured version, output,
command arguments, sorted input paths, and every input file's bytes. A relative
first command executable is also hashed when it exists as a file.
Adopted built-in generators include their standard Luau output version and
project formatter options in the cache identity. They format typed staging
files with Tua's shared formatter before publishing or fingerprinting them;
plain Lua data and binary assets are unchanged. External importers own the
syntax and formatting of their generated source.

On a cache hit, Tua validates the manifest and every cached output before
materializing them. Corrupt or incomplete entries are discarded and rebuilt.
When a new manifest removes a previously owned output, Tua removes that stale
materialized file. Old content-key directories are retained so switching input
versions can reuse them; cache garbage collection is intentionally left to the
user or CI environment for now.

Do not commit `.tua/cache`. Generated source directories may be ignored or
committed according to the project's reproducibility policy, but Tua will not
overwrite a different, unowned file already present there.

An error diagnostic in an importer manifest fails the check or build and preserves
the previously materialized outputs of that pipeline. Repeating the build with the
same cached error preserves them too. Fix the source input and rebuild to publish
the corrected outputs.

## Command Behavior

- `tua check` runs or restores pipelines before checking generated modules.
- `tua build` runs or restores pipelines before discovery, checking, and
  emission.
- `tua watch` watches pipeline input roots in addition to source and declaration
  roots. An input content change reruns the pipeline and starts a fresh warm
  build session over the new generated files.
- `tua lint` does not execute external tools.
- Language server, API and MCP analysis requests never execute importers. They
  index generated files already materialized by explicit `check`, `build` or
  `watch` commands; editor file watching observes subsequent changes.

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
