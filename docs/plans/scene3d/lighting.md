---
icon: lucide/sun
---

# Lighting studies for Scene3D

Windmill Lane combines painted sprites with a heightfield. Its vegetation has
baked-in highlights. Its indexed meshes supply surface normals, and its sky has
a moving cloud map and a sun direction. The first study asks how much ground
lighting can anchor those sprites while preserving the original art and the
RG35 frame budget.

## Experimental daylight world

The opt-in daylight world now owns a directional sun and cached shadows.
The Nature acceptance scene places two cars from a shared multipart asset,
moves one, and rotates the sun independently of the camera. The regression
checks instance isolation and the shadow update count. The authoring API is
documented in [Placement, terrain and water](../../features/experimental-3d/surfaces.md).
Desktop visual review and handheld qualification remain open before making
daylight a project default.

## Visual default for new 3D projects (proposed)

A new project should be able to place a colored box, a ramp, a textured GLB
and a tree in an empty world and get a coherent painted daylight scene on the
first draw. The author supplies geometry and base colors. The renderer supplies
a sun direction, diffuse sky fill and a gentle transition between lit and
shaded surfaces. The street scene is the visual reference for readable façades,
distinct roof planes and depth between buildings. Exact street composition,
weathering, wires and silhouettes still come from the scene and its assets.

Start with one shared, single-pass diffuse response for solids and meshes.
Use transformed surface normals, including for nonuniformly scaled instances.
Keep base-color textures legible and let authored canopy normals shape the
light across a whole tree. Keep an explicit unlit path for prelit models,
sprites and emissive art. Give a project one place to change the sun and
shadow tint; per-object material setup should be optional. Evaluate a restrained
sky and distance haze separately, including how an authored sky or fog takes
precedence. Reserve outlines, specular bands and contact shadows for the
surfaces that need them.

Qualify the default on two scenes. First use the empty-world exercise above
with zero lighting setup. Orbit with the sun fixed, then rotate the sun with
the camera fixed. Next use a small original street corner with a balcony,
window, overhead wire, tree and distant façade. Capture matching views of
unlit and proposed defaults. On the RG35 measure pre-present work, p90 frame
time and draw calls at 640 × 480. Check the original mill and arena for
double-lighting of baked artwork and verify a 2D package still omits Scene3D.
Provide an explicit compatibility choice for existing projects before changing
their appearance. This milestone changes the proposed new-project default;
the current indexed-mesh pass still displays unlit base color.

The [street scene comparison](street-rendering-comparison.md) defines matched Unity and Tua captures, visual acceptance criteria and a separate zero-setup test for the default.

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
- **God rays.** Integrate scattered sunlight along the camera ray until the first
  opaque surface or 40 world units. Each of 18 staggered samples tests its own
  visibility to the sun and moving cloud cover. Exponential transmission weights
  the visible air along the path. The phase function favors a sunward view while
  keeping shafts visible from the side. Nearby trees cast light-space shadows
  with the same trunk, branches and cutout crowns used by the detail renderer.

The terrain mask stores obstruction, diffuse incidence and projected shadow in
a 97×97 RGB field. A shader combines that field with the original painted
texture in a 384×384 canvas when the layer or quantized sunlight changes. The
terrain uses its ordinary mesh, UVs, depth and fog. A mesh can now sample a live
LÖVE Canvas. The caller owns its lifetime. The scene allocates the shaft shader and depth targets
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

## Original sky-only study on RG35XX Plus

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

## Volumetric replacement

Game commit `446665a` replaces the sky overlay. The 384×384 orthographic map
contains terrain, swaying tree cutouts, poles, wires, fences, and the mill frame
and rotor. It refreshes around seven times per second and when the sun elevation
changes. The perspective camera captures opaque depth every frame, including
the detailed tree silhouettes. Integration happens before the bicycle, lens warp
and HUD. The light-side tree silhouette uses a single upright cutout at all LODs.
The finite sample count and slower caster updates limit moving-shadow detail.

A camera sweep across a real tree recorded open, partially covered and fully
covered views. A deterministic blocker test on desktop and the physical RG35
measured red-channel scattered light beside the sun of 0.447, 0.180 and 0.098
respectively. The camera ray directly into the full blocker went dark on desktop.
Native readbacks also reconstruct a known box depth in both projections.

The handheld dry replay alternated shadows, shafts, shafts, shadows. Across
two 150-frame samples per mode after warmup, mean run median / p90 went from
16.39 / 22.47 ms to 17.16 / 28.12 ms. Total frames divided by elapsed time
went from 59.7 to 49.8 FPS. The volumetric effect remains opt-in. A
reduced-resolution pass with depth-aware upsampling is a candidate for
recovering frame time while keeping thin foreground silhouettes.

## Local light casting through an opening

Game commit `db1419b` replaces the camera-wide solar-disk multiplier with local
single scattering. A roof fixture tests two solid overhead panels separated
by a narrow opening. A horizontal camera looking away from the sun crosses
from a shadow into the projected opening and back into shadow. Desktop and
RG35 readbacks measured 0.000, 0.125 and 0.000 red-channel scattered light.
The result uses a sun depth map, camera depth and finite sampling. Fine foliage
is limited by the 384×384 light map and its roughly seven updates per second.

On the RG35 dry lane replay at 480×270, shadows alone averaged 59.5 FPS and
the cast-light mode averaged 44.3 FPS over 300 timed frames per mode. Mean
run median / p90 went from 16.38 / 21.74 ms to 17.11 / 39.09 ms. Grouping
depth-only crown submissions by texture preserved five matched images and
reduced average draws from 83.4 to 62.7, but p90 rose to 51.1 ms. Keep the
original caster submission order in this study. Frame pacing on light-map
refreshes remains a limitation.
