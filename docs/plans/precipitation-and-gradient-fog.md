---
icon: lucide/cloud-rain
---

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
rainy ride) matched the original scene pixels. On the RG35, the combined endpoint,
puddle and direct-target changes took the lane's rainy ride from 21.58 to 20.98 ms
median and from 31.89 to 29.86 ms p90. Dry median increased from 15.96 to
17.45 ms and dry p90 from 23.02 to 29.09 ms. These two trials per build measure
the changes together. Profiling the dry render path independently is still open.

Work through these experiments in order. Build each comparison from clean inputs
and verify the bundled renderer before timing. Use a fixed simulation and camera
route, report median and p90 frame time, and keep instrumentation runs separate
from timing runs. Record the device, scene resolution and draw distance.

| Step | Experiment | Acceptance check |
| --- | --- | --- |
| 1 | **Spatial chunks.** Index static trees, fences, wires and windmill supports in X/Z cells at scene construction. Keep a conservative sphere around all member bounds. Test the cell before visiting its members. | Match the flat renderer's pixels at range and cell boundaries, across camera rotation and wind motion. Count visibility tests including cell overhead, compare draw calls and time both the open lane and a view into the grove. |
| 2 | **Hierarchical LOD.** Prototype one distant grove impostor per group. Switch by projected size with separate enter/exit thresholds. | Compare silhouettes, parallax, wind motion, and transitions while riding in both directions. Record draws and frame time against chunks alone. |
| 3 | **Sky overdraw.** Compare the full-resolution sky with a smaller sky canvas and with shading the sky only in uncovered pixels after opaque depth is available. Draw translucent paint afterward. | Measure looking level, down and up. Inspect moving clouds, the horizon and cutout edges. Include extra pass and upscale costs in the timing. |
| 4 | **Occlusion culling.** Build a wall-heavy fixture and a matching open plaza. Test groups against conservative opaque wall proxies. | Measure rejected groups, CPU test cost and p90 on both routes. Require the entire group bound to be hidden. Verify windows, moving characters, doorway crossings and a camera inside a bound. |
| 5 | **Rooms and portals.** In an authored indoor fixture, traverse rooms through visible door and window openings before testing props. | Compare with ordinary frustum and range culling. Test several visible rooms, multiple entrances and a camera crossing a doorway. Check for missing objects and measure traversal overhead. |

Godot rasterizes simplified occluders on the CPU and tests object bounds against
them. An open field with thin rails and alpha-cutout foliage has few dependable
occluders. A wall-heavy fixture is a better first test for Tua. GPU visibility
queries also have issue and synchronization costs. Avoid waiting for an individual
prop's result before submitting the next draw. [Godot occlusion culling](https://docs.godotengine.org/en/stable/tutorials/3d/occlusion_culling.html) · [GPU Gems 2, hardware occlusion queries](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-6-hardware-occlusion-queries-made-useful)

### Step 1 results

Windmill Lane commit `835ea8d` builds 16-unit horizontal chunks at load time.
Each chunk sphere encloses every member sphere, including long wires and moving
tree crowns. The upper-level test can reject the members together. The surviving
trees still use individual LOD. The helper is local to the demo while its API is
being exercised. The distant grove prototype and decision are recorded below.

RG35XX Plus, 32-unit range, fog and wind enabled, 150 timed frames after 90
warmup frames per phase, two runs per build and route. Each cell shows flat → chunked.
Frame times are means of per-run medians or p90s. Visibility counts come from a
separate instrumented desktop replay of the same route and include chunk tests.

| View | Visibility checks/frame | Draws/frame | Median ms | p90 ms |
| --- | --- | --- | --- | --- |
| Stationary lane, rain | 188 → 190 | 68 → 64 | 21.09 → 20.70 | 29.78 → 29.69 |
| Lane bicycle, rain | 188 → 185.7 | 78.2 → 71.5 | 20.98 → 21.00 | 29.86 → 29.68 |
| Stationary grove, rain | 188 → 79 | 79.4 → 74.4 | 16.69 → 16.70 | 23.74 → 24.21 |

Grouping changes submission order and therefore batching. Fewer draws and fewer
member tests in the grove did not translate to a consistent frame-time gain at
this population. Keep the existing 16-unit size provisional. Ten fixed views across
the lane and grove matched the original scene pixel for pixel. An emitted-Lua bounds
regression sweeps perspective and orthographic cameras across cells and range limits.

### Step 2 results

Keep the distant grove prototype opt-in in Windmill Lane (`785b394`).
Eleven groups of at least three trees have eight baked headings each, about 1.23 MiB
of RGBA pixel storage before driver overhead. Disabled mode skips baking. A group
crossing the range limit retains its individual trees. A 44/56 projected-pixel
hysteresis band separates entry and exit. The group's wind bend moves its canopy.

The 32-unit default replay selected zero grove sprites in all four phases. On the
unlimited rainy ride, the prototype submitted 2.67 grove sprites representing
10.69 member trees per frame on average. Two physical RG35 trials per condition
averaged 78.0 → 74.1 draws, 22.89 → 22.77 ms median and 31.98 → 31.05 ms p90.
The default-range comparison was one trial each and gives no basis for a speedup.

A fog-off forward/reverse sweep and turn showed shifted crown positions in the
distant silhouette. Frames inside the detailed range matched exactly in the sampled
comparison. The fixed horizontal views approximate parallax and the group shares
one wind displacement. The small timing change at unlimited range does not justify
the visual and memory costs as a default, or a new public Tua API. The next trial
is step 3: compare sky shading cost at different camera pitches.

### Step 3 results

Windmill Lane now uses the full-resolution sky in the solid pass after opaque and
cutout geometry (game commit `2626d2d`). On the physical RG35XX Plus, the comparison
used the same rainy simulation, 32-unit range and 480×270 scene in all six runs.
The order was full, half, depth, depth, half, full. Each view warmed up for 90
frames and measured 150. Each cell below gives the mean of two run medians and
the mean of their p90 values in milliseconds, including presentation and upscale.

| Rainy view | Full sky first | Half sky first | Full sky through depth |
| --- | ---: | ---: | ---: |
| Level | 21.17 / 29.53 | 20.15 / 28.76 | 19.38 / 27.87 |
| Down | 16.69 / 20.79 | 16.67 / 19.62 | 16.66 / 18.92 |
| Up | 16.83 / 24.07 | 17.04 / 24.92 | 16.70 / 23.15 |
| Bicycle | 21.30 / 29.27 | 20.38 / 29.23 | 19.61 / 28.53 |

The depth path kept draw counts equal to the original. Ten deterministic desktop
scene captures matched the original exactly, including moving clouds behind trees,
horizon, night, Panini, and the rainy bicycle. The half-resolution experiment added
one draw and visibly changed the sky. The biggest median gains came in the level
and bicycle views. Looking down stayed near the 16.7 ms display interval. The next
experiment is conservative group occlusion on paired wall and open-plaza routes.

### Step 4 results

The standalone Windmill Lane benchmark (game commit `ec09294`) checks a group
sphere against the four perspective edge planes of a rectangular wall panel and
the plane behind which the whole sphere must lie. Six opaque panels leave a window
and a walk-through doorway. The matching open plaza omits the panels. The fixture
supports XY-aligned panels and perspective cameras. It keeps 102 group bounds
fixed while switching between 3 and 12 painted billboards per group.

The physical RG35XX Plus ran each layout and density at 480×270 and a 32-unit
view distance. Each condition ran twice in mirrored order with 60 warmup frames
and 180 measured frames. Each cell lists the mean run median / mean run p90
in milliseconds. Separate profiling runs timed preparation and sphere tests
including timer overhead.

| Route and population | Frustum and range only | With wall occlusion |
| --- | ---: | ---: |
| Walls, 306 billboards | 16.69 / 16.86 | 16.68 / 16.81 |
| Plaza, 306 billboards | 16.69 / 16.89 | 16.68 / 16.85 |
| Walls, 1,224 billboards | 28.82 / 37.01 | 16.73 / 23.65 |
| Plaza, 1,224 billboards | 28.21 / 36.15 | 28.09 / 36.23 |

On both wall routes, occlusion rejected 38.3 of 72.5 eligible groups per frame,
with 0.31–0.35 ms spent preparing and testing proxies. The plaza took the empty
proxy-list path. That control does not measure the cost of many ineffective
occluders. Desktop readbacks matched every pixel along both routes at both
densities, including a moving billboard, looking through the window, crossing
the doorway and entering a group bound. Separate geometry checks cover tangent
spheres, a camera in the panel plane and viewing the back of a panel.

Keep the prototype available for dense authored interiors. The ordinary outdoor
demo has few opaque walls. The measured benefit applies to submission-heavy
painted groups and still leaves the dense wall route above 16.7 ms at p90.
Step 5 will compare room and portal traversal across multiple connected rooms,
including multiple entrances and a doorway crossing, before choosing a public API.

### Step 5 results

Game commit `753cb7f` adds four consecutive rooms to the handheld benchmark.
Starting from the camera room, each visible doorway or window clips the incoming
horizontal ray interval. Disjoint openings retain separate intervals. When none
survive, the remaining rooms skip all prop submission. The baseline visits every
room with the same geometry, camera, simulation and per-group frustum/range test.

On the RG35XX Plus at 480×270, the camera looks through multiple entrances,
walks through two doorways and faces back down the chain. The 32-unit replay
used two trials per condition in mirrored order, each with 60 warmup and 180
measured frames. Values are mean run median / mean run p90 in milliseconds.

| Population | Frustum and range only | Room traversal plus frustum and range |
| --- | ---: | ---: |
| 306 painted billboards | 16.69 / 16.86 | 16.69 / 16.85 |
| 1,224 painted billboards | 26.53 / 37.21 | 16.73 / 24.84 |

Separate profiling runs visited 2.65 of four rooms per frame. The mean number
of groups passing the frustum and range tests fell from 65.3 to 33.1. Traversal
took 0.040 ms per frame including timer overhead. At both populations, desktop
readbacks matched every pixel throughout the 240-frame route. Additional tests
cover a second entrance as the only sight line into a third room, a blocked
gap between entrances, the eye on a partition and reverse traversal.

All five rendering experiments have measurements. Keep room visibility opt-in
and benchmark-local while designing the reusable Tua API. The fixture assumes a
level camera along a chain of parallel partitions and props wholly inside their
assigned room. A general API needs qualification for arbitrary camera rotations,
cycles and alternate paths, moving props spanning rooms, and cameras outside the
authored graph. The dry-scene follow-up below isolates the earlier outdoor regression.

### Dry-scene follow-up

Game commit `c4ba27e` isolates the original stationary daylight phase. The
RG35XX Plus ran the archived gameplay packages with an identical benchmark
entry point, rain off before the first update, fog on, 32-unit range and a
480×270 scene. Each of four builds ran once in each order position across four
blocks. Each run warmed up for 90 frames and measured 150. Median and p90 below
are means of the run percentiles. FPS uses all 600 frames divided by elapsed time.

| Dry build | Median ms | p90 ms | Mean FPS | Draws |
| --- | ---: | ---: | ---: | ---: |
| Original wind and scenery | 15.94 | 22.57 | 58.37 | 66 |
| Endpoint reuse and puddle grouping, composited canvas | 15.89 | 22.78 | 58.38 | 66 |
| Same code, direct canvas with sky drawn first | 17.99 | 28.61 | 50.15 | 65 |
| Current chunks and depth-tested sky | 16.29 | 21.80 | 59.62 | 61 |

The two middle archives differ only in the gameplay entry point binding the
depth-enabled destination and passing it to the world draw. This isolates the
historical slowdown to that canvas path on this handheld. In one separately
instrumented run per build, game update averaged 0.25–0.27 ms. Draw callback
time actually fell from 15.26 to 14.95 ms on switching to the direct canvas.
Mean elapsed frame time outside those two callbacks rose from 1.63 to 4.80 ms.
That interval includes presentation and frame pacing. These measurements do
not distinguish driver synchronization from GPU work.

Keep the current depth-tested sky and direct canvas. The current build recovers
the historical throughput and p90 loss, although its median is 0.35 ms higher
than the original. A further experiment bypassed the display shader on dry,
daytime rectilinear views. Twelve sampled scene images matched exactly, including
rain clearing and return to daylight. Four trials per condition measured
59.73 versus 59.81 FPS and 21.84 versus 21.83 ms p90. Keep the existing shader
path. This closes the dry-start investigation for the measured route.
