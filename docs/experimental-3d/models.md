---
icon: lucide/box
---

# Meshes and animated models

Build an indexed mesh when the game supplies its own triangles. For a model with clips, keep animation playback with the actor. The clip-transition and marker examples below show where to read pose changes and trigger gameplay events.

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

## Transition between imported model clips

In `examples/scene3d-actors`, press **W** to walk and **Space** to attack. Call `player:transitionTo("walk", 0.2)` to blend from the visible local joint pose into the advancing walk clip over 0.2 seconds. Translation and scale interpolate linearly. Rotation follows the shortest quaternion arc. Interrupting a transition starts from the current visible pose. Pausing freezes both clocks. Seeking cancels the blend and samples the destination clip. A zero duration switches immediately. Each instance owns its pose and shares its model resources.

## Trigger gameplay at a clip marker

The zombie's attack reaches full extension at 0.5 seconds. After each simulation update the example reads `attacker:markerCrossings("attack", 0.5)`. A nonzero count can trigger a contact check or a sound; looping clips can return multiple crossings after a long frame. The count covers the previous time exclusively and the new time inclusively. Marker times are in seconds, greater than zero and up to the clip duration. Trigger immediate actions when starting a clip. Reading the count twice gives the same answer. Play, transition and seek clear it. During a blend the destination clip supplies the timing. A paused or zero-length update reports zero.
