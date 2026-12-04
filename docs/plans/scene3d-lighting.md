# Lighting studies for Scene3D

Windmill Lane combines painted sprites with a heightfield. Its vegetation has
baked-in highlights. Its indexed meshes supply surface normals, and its sky has
a moving cloud map and a sun direction. The first study asks how much ground
lighting can anchor those sprites while preserving the original art and the
RG35 frame budget.

## Playable experiment

Use L on desktop or L2 + Start on the handheld to step through the original
view, contact AO, sun, shadows and shafts. Each mode adds one layer. Use clear
daylight to inspect the differences, then start a shower or change time of day.
The preview remains opt-in.

- **Ambient occlusion.** A soft footprint around each tree approximates the loss
  of ambient light under the canopy. It stays anchored to the terrain during
  camera and wind motion.
- **Directional lighting.** Terrain slope normals determine diffuse sunlight
  against a cool ambient term. Sun intensity decreases with storm and evening.
- **Shadows.** The ground receives a projected soft crown silhouette from each
  static tree. Projection accounts for the receiver's sampled elevation. The
  prototype uses the daylight direction throughout the fade. The mill, moving
  actors, trunks and foliage do not cast geometry-accurate shadows.
- **God rays.** For visible sky pixels, sample three positions below the cloud
  deck. Trace toward the sun to estimate which positions receive light through
  the moving cloud texture. Bias the result toward the sun and fade it with
  overcast weather and sunset. Opaque foreground pixels retain their silhouettes.
  This version has no foreground scattering between the camera and an object.

The terrain mask stores obstruction, diffuse incidence and projected shadow in
a 97×97 RGB field. A shader combines that field with the original painted
texture in a 384×384 canvas when the layer or quantized sunlight changes. The
terrain uses its ordinary mesh, UVs, depth and fog. A mesh can now sample a live
LÖVE Canvas. The caller owns its lifetime. The sky compiles the shaft variant
on first use. Measure the first activation separately from steady gameplay.

## Follow-up experiments and API decisions

| Experiment | Acceptance check |
| --- | --- |
| Reusable directional light and ambient term | Test a rotated, nonuniformly scaled mesh under the same sun as a box and a ramp. Provide an explicit unlit material for painted sprites. Compare fog, alpha cutouts and two simultaneous views. |
| Shadows from moving objects | Compare a terrain-projected contact shadow with a small orthographic sun shadow map. Use the windmill blades, a moving actor, a ramp and a cutout crown. Inspect slope bias, detached shadows and edge shimmer during motion. Measure caster draws and texture memory. |
| Generalize ambient occlusion | Compare authored or baked AO on the mesh with short-range depth sampling at reduced resolution. Inspect contacts at a crate, inside corners and at billboard edges while moving the camera. Record total cost including depth access, filtering and upscale. |
| Shafts through foreground foliage | Compare the sky-only path with a reduced-resolution light occlusion mask and radial sampling. Inspect branches, a sun just outside the view, Panini projection, foreground leakage and camera turns. Include mask generation and compositing in the timing. |

Keep lighting view-local and independent of collision and visibility culling.
Qualify one shared sun across terrain, primitives and sprites before naming a
public light API. Include unlit parity, moving frames, memory, first-use cost,
median and p90 in each rollout decision. Godot's static lightmap workflow and
the GPU Gems occlusion-mask method provide comparison points for the next trials.
[Godot LightmapGI](https://docs.godotengine.org/en/stable/tutorials/3d/global_illumination/using_lightmap_gi.html) · [GPU Gems 3, volumetric light scattering](https://developer.nvidia.com/gpugems/gpugems3/part-ii-light-and-shadows/chapter-13-volumetric-light-scattering-post-process)

## RG35XX Plus results

Game commits `890e1ec` and `22960ee` contain the playable comparison and baked
mask. The dry replay used a 480×270 scene, 32-unit range, 90 warmup frames and
150 measured frames. Each mode ran twice in mirrored order on KNULLI/Mali-G31.
Values below are the means of the two run medians and p90s. All five modes
submitted 61 draws per measured dry frame.

| Layer | Median ms | p90 ms |
| --- | ---: | ---: |
| Off | 16.59 | 20.89 |
| Contact AO | 16.49 | 22.76 |
| Sun | 16.52 | 22.81 |
| Crown shadows | 16.50 | 23.38 |
| Sky shafts | 16.44 | 21.97 |

A separate weather replay ran once per endpoint. Off / all effects measured
19.17 / 19.49 ms median in stationary rain and 19.70 / 18.88 ms on the rainy ride.
Clearing p90 rose from 22.21 to 25.49 ms. A repeated clearing trial would help
isolate the cost of refreshing the terrain texture during transitions.

The steady-state runs used the original first-frame mask bake. In a separate
cold-toggle trial that first AO frame took 1,016 ms. Shipping the same mask as
a 6.6 KiB PNG reduced it to 89 ms in the revised package. First enabling shafts
still took 149 ms. Twenty matched desktop views across all five modes had
identical scene pixels before and after moving the bake. Cycling back to off
restored the baseline image. The native Tua readback suite also checks a live
Canvas texture in both projections and submission orders.

Keep the study opt-in. Before adopting it as a game default, warm up the
selected shaders and mesh during scene loading and measure loading time, first
visible frame and repeated weather transitions on the handheld.
