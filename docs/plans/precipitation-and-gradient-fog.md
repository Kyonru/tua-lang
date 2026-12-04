# Precipitation rendering, then gradient fog

Proposed implementation sequence for Tua Scene3D. Windmill Lane is the integration fixture. The first milestone ends with a measured renderer decision. Fog work starts after that decision, including if the current renderer wins.

## 1. Establish the precipitation comparison

Use Tua `db2be0d2` and Windmill Lane `7025bec` as the reference. On the RG35XX Plus, stationary rain took 30.39 ms median in one ablation run. Suppressing drop and splash drawing while continuing simulation took 19.98 ms. The 10.41 ms difference is the opportunity to investigate. It includes CPU submission and GPU work.

Extend the existing replay with a renderer selector. Feed both renderers identical seeded particle states and camera poses at fixed simulation ticks. Measure wall-clock frame time separately. Cover stationary daylight, stationary rain, riding through rain, and clearing weather. Keep the 480×270 scene, cloud shader, up to 600 drops, splash timing, puddles and terrain samples fixed. Alternate baseline and candidate runs on the RG35. Record at least three runs each, with the same warmup, median and p90 frame times, draw calls, uploaded bytes and batch capacity. Check the desktop LÖVE build too.

## 2. Prototype and qualify a reusable GPU particle batch

- Keep spawning, wind, lifetimes and terrain contacts in the game's existing CPU simulation for the first comparison. A camera change or a second draw of the same tick must show the same rain.
- Give the renderer one reusable buffer of world-space streak endpoints, widths and colors. Upload the active range once per tick and expand the camera-facing ribbons in the vertex shader. Compare instanced quads where supported with a streamed mesh fallback. Use the same path for splash strokes. Windmill Lane owns the meaning of a raindrop.
- Exercise empty and full batches, growth, release, and two cameras. Compare terrain contacts, occlusion by the fence, and streaks crossing the near plane on a fixed replay. Check that clearing weather returns to the dry frame budget.
- **Decision:** adopt the batch if wet median and p90 improve beyond baseline run-to-run variation with equivalent visuals and bounded memory. Report the recovered portion of the 10.41 ms gap and the remaining distance to 16.7 ms per frame. If gains are inconclusive, profile update, upload and fill separately, retain the faster path, and record the result before starting fog. Publish the typed API, integration example and benchmark together if the batch earns its place.

## 3. Implement artist-controlled fog in the existing scene pass

Start with shading only. Propose an optional per-view fog profile containing an RGBA distance ramp and start/end depths in world units. RGB selects the atmospheric color and alpha its strength. Sample at clamped linear camera depth and blend the shaded surface toward the ramp color. Apply the same depth convention to terrain, meshes, billboards, strokes and precipitation. Preserve cutout coverage and painted-effect opacity. Keep the HUD outside the pass.

In Windmill Lane, author daylight, sunset and rain ramps alongside their sky horizon colors. Blend profiles during existing light and storm transitions. Test clear foreground detail, a violet middle ridge against a peach horizon, a camera looking up through tree branches, and two views with different profiles. The artistic reference is Jane Ng’s explanation of Campo Santo’s distance palette. [The Art of Firewatch, slide 50](https://media.gdcvault.com/gdcchina15/slides/Ng_Jane_Art%20of%20Firewatch_EN.pdf#page=50)

## 4. Use fog to shorten draw distance safely

Expose a separate optional per-view draw distance. Check bounds before submitting a patch or compound prop. With the same camera depth used by the shader, a sphere is entirely beyond the cutoff when `centerDepth - radius > drawDistance`. Test a 16-unit cell straddling the cutoff and a camera moving across it in both directions.

Fade grass into the terrain before skipping its patch. Transition a tree to its distant sprite while fog builds, and keep the cheap ridge mesh as the backdrop. A fully tinted tree can still make a visible silhouette against a differently colored sky. Keep that silhouette, substitute an impostor, or match the backdrop before removing it. Draw-distance policy applies to rendering only. Collision and gameplay queries continue to use the world.

## 5. Release evidence

Replay the same long view and rainy ride with the precipitation decision fixed. Compare **fog off**, **fog shading only**, and **fog plus distance culling**. This isolates the ramp's cost from the work saved by shorter visibility. Record frame-time distributions, submitted patches and draw calls on the RG35. Capture motion through a cutoff, a clear-to-storm transition and a contrasting skyline in perspective and orthographic views. Publish the example palettes and measured cutoff settings with the API docs. Keep fog available as an artistic effect even if a particular scene gains little from distance culling.

## Precipitation decision

Adopt the instanced stroke batch for Windmill Lane. On the RG35XX Plus (Mali-G31),
three runs per renderer used 240 fixed ticks per phase, with 90 warmup ticks.
The table reports the median of the three run medians and of the three run p90s in ms.

| Phase | Immediate median / p90 | Instanced median / p90 |
| --- | --- | --- |
| Dry | 15.84 / 22.70 | 16.18 / 22.97 |
| Stationary rain | 29.26 / 38.71 | 22.29 / 31.30 |
| Rainy ride | 29.63 / 40.08 | 22.94 / 32.47 |
| Clearing | 19.96 / 27.93 | 18.14 / 26.42 |

Stationary rain recovered 6.97 ms of the earlier 10.41 ms ablation gap and remains
5.6 ms above the 60 FPS budget. Its median ranged from 29.18–30.09 ms for immediate
strokes and 22.15–22.54 ms for instancing. Submissions averaged 72 draws versus 71,
7,495 instance bytes per frame and 576 allocated instance slots across both batches.
One forced fallback run measured 31.67 ms median in rain. A desktop readback compared
the two paths through an occluder in both camera modes across growth and reuse.
The next milestone is fog shading alone, followed by a separate distance-culling comparison.

## Gradient fog shading decision

Windmill Lane enables the per-camera three-stop palette by default. Authors can position
the middle stop independently and scale the overall opacity. The demo brings the middle
hue to 36 units in clear weather and 23 in heavy rain. Stop RGB and alpha interpolate
with linear camera depth in the world shader. The reference describes an RGBA ramp
with separate controls for distance and overall contribution. [Harry Alisavakis,
Firewatch multi-colored fog](https://halisavakis.com/my-take-on-shaders-firewatch-multi-colored-fog/)

RG35XX Plus, 480×270 scene, instanced rain, three fixed-tick trials per condition,
150 timed frames per phase per trial. The table gives medians across the three
trial medians and p90s in milliseconds. Live input was disabled during playback.

| Phase | Fog off median / p90 | Fog on median / p90 |
| --- | --- | --- |
| Dry | 15.91 / 22.84 | 15.99 / 22.90 |
| Stationary rain | 22.56 / 32.00 | 22.19 / 32.18 |
| Rainy ride | 23.26 / 33.12 | 23.22 / 32.78 |
| Clearing | 17.94 / 26.18 | 18.06 / 26.05 |

Draw counts and precipitation workload matched in every phase. Shading alone showed
no consistent frame-time change on this device. The next comparison is conservative
distance culling against this fog-on baseline. Preserve skyline silhouettes, test
straddling bounds in motion, and measure rejected and submitted scenery patches.

## Scenery distance comparison

Windmill Lane now offers 20, 32, 48, 72 and unlimited units of forward draw depth.
The default is 32. At maximum fog density the horizon color reaches full opacity by
20 units in rain and 30 in clear weather. The scenery cutoff applies to bounded
vegetation patches, trees, strokes and puddles. Terrain and the inexpensive skyline
mesh supply the backdrop. The L2 controls allow fog and range to be compared independently.

Measured on the same RG35XX Plus, two fixed-tick runs per range, with identical rain
uploads. On the rainy ride, unlimited / 32 / 20 units averaged 86.5 / 78.8 / 65.4
draws per frame. Mean trial medians were 23.58 / 21.45 / 18.82 ms and mean p90s were
33.56 / 30.45 / 27.40 ms. Stationary rain medians were 22.29 / 21.27 / 19.01 ms.
The dry median showed no benefit at 20 units versus unlimited (16.67 / 16.24 ms).
Regression readbacks verify that a patch crossing the cutoff is submitted and that a
patch entirely beyond it issues no draw.

## Follow-on rendering experiments

Windmill Lane now reuses rain endpoints and groups the 90 puddles along the ruts
into 12-unit sections. The full-canvas draw path keeps sky and world color in one
target, preserves the depth-tested cutouts and alpha-blended puddles, and skips the
intermediate scene composite. Five fixed desktop views (day, Panini, dusk, night,
rainy ride) matched the original scene pixels. Handheld timing for these changes
is still open.

| Experiment | Suitable scene and decision |
| --- | --- |
| Spatial chunks and hierarchical LOD | Extend the existing vegetation patch bounds to groups of trees, fence and wire segments. Reject a whole group before traversing its children. Try a single distant grove impostor with a wind-expanded bound. Compare CPU submission time and total draws across the open lane and a crowded grove. |
| Pixel cost and overdraw | The sky shades every scene pixel before terrain covers much of it. Compare a lower-resolution sky against rendering the sky only in uncovered pixels after opaque depth is available and before translucent paint. Record windy cloud motion, cutout edges and frame times with the camera level and pointed up. |
| Occlusion in dense levels | Build a small block of opaque buildings with one route behind a wall and another looking across an open plaza. Test coarse group bounds behind simple opaque wall proxies. Cull only when the entire bound is hidden. Record test cost, rejected groups, avoided draws and p90 frame time on both routes. Keep moving objects, window openings and a camera crossing a doorway in the correctness fixture. |
| Rooms and portals | For an authored indoor level, traverse adjacent rooms through visible door and window openings before testing individual props. Compare against ordinary frustum and range culling with several rooms visible and with the camera in a doorway. |

Godot rasterizes simplified occluders on the CPU and tests object bounds against
them. An open field with thin rails and alpha-cutout foliage has few dependable
occluders. A wall-heavy fixture is a better first test for Tua. GPU visibility
queries also have issue and synchronization costs. Avoid waiting for an individual
prop's result before submitting the next draw. [Godot occlusion culling](https://docs.godotengine.org/en/stable/tutorials/3d/occlusion_culling.html) · [GPU Gems 2, hardware occlusion queries](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-6-hardware-occlusion-queries-made-useful)
