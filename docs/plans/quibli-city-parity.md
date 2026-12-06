# Match Quibli City shots in Tua

**Goal.** From a clean build, render the same City street from the same cameras in Unity and Tua. The final color images should be close enough that switching between them preserves the composition, materials, lighting and atmosphere. A second author should get the same Tua images from the scene and asset inputs with one capture command.

This is a proposed implementation plan. Reference captures, scores and hardware timings are pending. The [painted daylight plan](scene3d-lighting.md) owns the new-project defaults. This experiment establishes how closely those defaults and a small set of reusable material features can reproduce an authored scene.

## Two tests of the renderer

- **City parity.** Use the actual resolved Unity scene, including prefab overrides and generated wire meshes. Transfer artist-authored material values and scene settings through one documented conversion. All cameras share the same converted scene, renderer settings and materials. Record every override and whether it belongs to the asset, material family or scene. Keep the third-party source assets and converted City payload local to the developer's fixture. Ship original fixtures, tooling and engine features independently.
- **Default appearance.** A separate original street corner uses plain base colors or textures, normals and a fresh Tua world. Capture the first draw before setting up any lights, custom shaders or post effects. Check whether roof and wall planes separate, the canopy reads as a volume, and the scene stays coherent during an orbit. A tuned City match alone cannot qualify the default. Exact pixel matching applies to the shared City scene.

## Reference shots and acceptance

Capture the Unity Game camera at **1280 × 720** on desktop. Record the exact matrices and clipping distances in the shot manifest. The saved City camera uses perspective, 60° vertical FOV and 0.1–500 clip planes. Read the effective runtime values for capture. The local reference project declares Unity 6000.6.12f1, URP 17.6.0 and linear color space.

| Shot | Camera and features to compare | Purpose |
| --- | --- | --- |
| Street overview | Start at the saved Main Camera. Mark three roof corners, two road edges and an overhead wire junction visible in the actual capture. | Composition, silhouettes, sky and depth haze |
| Façade detail | Frame a window, its surround, the underside of a balcony and the road or pavement below. Save that transform in Unity. | Texture scale, light bands, contact darkening, outlines and glass highlights |
| Reverse angle | Place a third camera across the street looking back at previously seen objects. Freeze it before material tuning and withhold its color image until qualification. | Detect view-specific shading and missing back-facing geometry |
| Moving check | Save a short lateral move and turn as explicit per-frame camera poses. Include at least one overlapping wire and roof edge. | Parallax, outline thickness, specular motion, popping and shimmer |

**Proposed desktop pass criteria.** Freeze the criteria after measuring repeatability in Unity and before tuning against Tua. For every still, require at most 1 pixel of reprojection error at the named landmarks, full-frame luminance SSIM of at least 0.98, and mean CIEDE2000 color difference at most 2 on visible scene pixels. Compute color differences from identically encoded sRGB outputs with the same white point. Report full-frame results and separate crops for roofs/wires, façades, street, glass and sky so a large uniform sky cannot hide a bad building. Inspect the native-size A/B blink and the motion sequence for missing features, displaced cast shadows and temporal artifacts. A visible missing wire or tracking highlight fails review even with passing aggregate scores.

Take two reference captures after independent resets. Freeze time, animation, wind, exposure and random effects where supported. Measure any remaining Unity-to-Unity variation. If grain or temporal sampling prevents repeatability, keep the untouched final beauty reference and add a deterministic pair with only the unstable effect disabled. Declare any masks or residual noise floor before comparisons. Never align the output images by warping, fit colors separately per shot, or replace 3D surfaces with reference-camera imagery.

## Milestones, in order

| Stage | Work | Evidence required to advance |
| --- | --- | --- |
| 1. Capture the reference | Build a local Unity capture command. Record the effective pipeline, renderer features, volume overrides, sun, shadows, fog, camera, render scale, AA, tone mapping, texture sampling and output encoding. Record engine and asset revisions. Save final beauty, post-disabled color, and flat material/object-ID views. | Two repeat captures per still, matching manifests and an explanation of any pixel differences. Inspect the authored overview before prioritizing features. |
| 2. Transfer the scene | Export the resolved hierarchy, meshes, submeshes, material slots, UVs, normals, instance matrices and textures. Include generated curves, overrides and negative/nonuniform scale. Convert axes once in the exporter. For each material family, list values transferred, baked or unsupported. | A disposable Tua build loads the scene. Compare flat-ID views and landmark projections. Resolve missing objects, winding, projection and layout before shader work. |
| 3. Establish the default | Capture current unlit output. Add a reusable directional light, sky fill, and ramp response for solids and imported meshes. Preserve authored normals and alpha cutouts. Give prelit art an explicit unlit path. Test a camera orbit and a rotating sun independently. | The original street corner passes the zero-setup test. In City, compare post-disabled color on directly lit and shadow-facing walls. Record progress against the unlit baseline. |
| 4. Match City material families | Match wall base/detail blending and UV tiling first. Add roof outlines only where the reference material enables them. Match glass highlight width and movement, then asphalt, metal and foliage. Use a neutral color patch to check linear lighting and output encoding. | At the façade and overview cameras, show paired crops and an error heatmap for each changed family. The same material must work on another building and angle. |
| 5. Match depth and final color | Compare sun shadows and contact darkening before fog, sky and clouds. Reproduce the effective depth haze. Add grading, bloom, stylized detail or grain individually when reference captures show a visible contribution. Profile each pass. | Save Unity/Tua pairs before and after post-processing. Name each remaining visible mismatch and the pass responsible. |
| 6. Qualify and decide defaults | Run all fixed shots including the withheld reverse angle, replay the motion path, rebuild from clean inputs and run the original corner again. Compare any handheld approximations with Unity renders at the same 640 × 480 framing. Check mill/arena baked art and 2D package isolation. | Per-shot scores and crops, synchronized motion, before/after timings and a record of shipped defaults, optional effects and outstanding gaps. |

## Measurement and ownership

Unity owns reference capture and scene export. The Tua fixture owns scene reconstruction and replay. The engine owns the reusable material, camera, depth and presentation behavior. Keep comparison scripts outside the game loop. Write one directory per shot with the manifest, both lossless color images, comparison crops and heatmap. Record renderer and build identities alongside every result.

Desktop parity is the visual gate. On the physical RG35XX Plus, replay the fixed cameras with debug drawing off. Reuse the mill convention of 24 warmup presents, 96 timed presents and three repeats. Record presented FPS, median and p90 frame times, pre-present work, draw calls and texture memory where available. Compare the same City workload before and after each feature. Describe any handheld-only changes and score that image separately. If a technique matches City but misses the handheld budget or degrades existing art, keep it selectable while qualifying a cheaper default.

**First deliverable:** the Unity reference pack, frozen shot manifest and a Tua flat-ID overlay of the overview. That overlay will tell us whether the next discrepancy belongs to scene transfer or rendering.
