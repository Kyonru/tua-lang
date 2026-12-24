---
icon: lucide/box
---

# Meshes and animated models

Build an indexed mesh when the game supplies its own triangles. For a model with clips, keep animation playback with the actor. The clip-transition and marker examples below show where to read pose changes and trigger gameplay events.

| Asset or effect | Starting point |
| --- | --- |
| A procedural sign or textured triangle built by game code | [Indexed mesh](#indexed-textured-triangles) |
| A reusable crate exported from a modeling tool | [Static GLB, glTF or OBJ import](../../tooling/asset-pipelines/index.md#static-scene3d-models) |
| A prop that receives daylight and casts a cached shadow | [Retained model placement](surfaces.md#place-models-in-a-daylight-world) |
| A rig with named clips and independent playback per actor | [Play an imported actor](#play-an-imported-actor) |
| Existing FBX source art | [FBX build-host conversion and supported profile](../../tooling/asset-pipelines/index.md#fbx-conversion-preview) |

## Indexed textured triangles

Create an indexed mesh once during loading. Each vertex supplies a position relative to the artist's pivot, a normal, and texture coordinates. Indexing starts at one. The base-color texture can be a LÖVE Image or Canvas. A mesh samples the current canvas contents on each draw. Finish drawing into the canvas before submitting the mesh, and release the texture after its last use. Windmill Lane uses a canvas to cache painted terrain with a lightmap. The current pass samples the base-color texture without lighting and uses the same alpha cutout and depth buffer as sprites.

```lua
local normal = { x = 0, y = 0, z = -1 }
local sign = Scene3D.indexedMesh(image, {
  { position = { x = -1, y = 0, z = 0 }, normal = normal, u = 0, v = 1 },
  { position = { x = 1, y = 0, z = 0 }, normal = normal, u = 1, v = 1 },
  { position = { x = 0, y = 2, z = 0 }, normal = normal, u = 0.5, v = 0 },
}, { 1, 2, 3 })

world:draw(camera, "solid", function(frame)
  frame:mesh(sign, { position = { x = -2, y = 0, z = 5 } })
  frame:mesh(sign, { position = { x = 2, y = 0, z = 5 }, yaw = 0.4 })
end)
```

Both submissions use one GPU mesh. Each pose can supply positive local-axis scale and pitch, yaw and roll in radians, following the same rotation order as box placement. Author a separate collider if the mesh should block movement or shots. Call `sign:release()` after its final draw. The caller retains the texture.

## Play an imported actor

From the framework checkout run `cd examples/3d/scene3d-actors`, then `tua dev`.
The project's `tua.toml` imports `models/zombie.glb` with the
`scene3d-model` pipeline and `animation = true`. Its output directory,
`src/generated/zombie`, determines the module name below.

Here is the playback loop for one actor, assuming the scene already has a
`world` and a `camera` with its viewport set:

```tua
local model = require("generated.zombie.model").load()
local actor = model:instance()
local pose = { position = { x = 0, y = 0, z = 0 } }
actor:play("walk")

function love.update(dt)
  actor:update(dt)
end

function love.draw()
  world:draw(camera, "solid", function(frame)
    actor:draw(frame, pose)
  end)
end
```

A second `model:instance()` can play an attack while the first keeps walking.
Update each player once and reuse its pose across views. Release the shared
model after the final draw of all its instances. Register a separate collider
when the actor needs to block a doorway or receive hits.

## Transition between imported model clips

In `examples/3d/scene3d-actors`, press **W** to walk and **Space** to attack. Call `player:transitionTo("walk", 0.2)` to blend from the visible local joint pose into the advancing walk clip over 0.2 seconds. Translation and scale interpolate linearly. Rotation follows the shortest quaternion arc. Interrupting a transition starts from the current visible pose. Pausing freezes both clocks. Seeking cancels the blend and samples the destination clip. A zero duration switches immediately. Each instance owns its pose and shares its model resources.

## Trigger gameplay at a clip marker

The zombie's attack reaches full extension at 0.5 seconds. After each simulation update the example reads `attacker:markerCrossings("attack", 0.5)`. A nonzero count can trigger a contact check or a sound; looping clips can return multiple crossings after a long frame. The count covers the previous time exclusively and the new time inclusively. Marker times are in seconds, greater than zero and up to the clip duration. Trigger immediate actions when starting a clip. Reading the count twice gives the same answer. Play, transition and seek clear it. During a blend the destination clip supplies the timing. A paused or zero-length update reports zero.

[Method signatures and return values](reference.md#models-and-playback) · [Option fields](records/index.md)
