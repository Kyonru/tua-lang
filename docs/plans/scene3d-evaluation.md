---
icon: lucide/clipboard-check
---

# Scene3D evaluation for Zombie Arena

## Decision

Keep developing the sprite-first arena on Tua. The strongest reason is that the same typed scene can answer a shot, a character clearance test and a mouse pick from another camera. The game already uses those answers for movement, cover and damage. Its 2D HUD, projectile pool and ECS can continue to own the parts they already implement. Keep the solid renderer opt-in until the packaged native Mac checks pass and the author reviews movement and visuals.

For a new game whose design depends on automatically generated navigation meshes and crowd avoidance, pushable rigid bodies, or artists composing many animated scenes in an editor, I would choose Godot today. Each of those requirements introduces a substantial subsystem or authoring workflow in Tua. A smaller API is an advantage for this particular arena while those systems remain optional.

## Scenarios and evidence

The judgments below address whether a game author can complete a task using the public API and how much behavior the game must supply. Tua results come from executable scenarios. Godot comparisons use its stable reference documentation. No Godot performance benchmark or independent usability session was conducted.

| Task | What worked in Tua | Where the author spends time |
| --- | --- | --- |
| Shoot through an opening gate | In the freight yard the same shot hits the closed gate, hits the target at 6.5 units after opening, and hits the gate again after closing. One placement handle updates the visible box and the query geometry. | Small amount of game code. The game owns when the gate moves and what a hit means. |
| Send a courier behind closed cover | A character moving straight at its destination stalls at the closed gate. A directed waypoint graph finds a three-leg detour. Blocking both lanes makes the goal unreachable. Reopening the gate selects the direct link. | Collision response solves local motion. The author describes the level connections and decides when to replan. |
| Land on a changing platform | At heights 1, 3 and 1 the yard’s downward capsule sweep contacts the platform halfway through a two-unit descent. The upward sweep clears the underside. | One-way surfaces are straightforward. The platform helper carries supported characters together, stops at a rider’s ceiling and leaves jumping characters detached. The game chooses departure velocity. |
| Inspect and collect an object from two views | A perspective camera and an overhead orthographic camera find the same pickup through an offset viewport. Its sensor never blocks the normal overlap. An out-of-range collection fails, the first valid collection succeeds, and a repeat fails. | A pickup needs one explicit query and removal. A retained sphere monitor reports entry, persistence and removal with one poll per tick. |
| Exchange a prop or animate two zombies | Packaged GLB, glTF, OBJ and opt-in FBX crates agree on triangles and texture data. Static bounds fit an off-center mesh to a rotated box. Two zombie instances share a mesh while one walks and the other can pause or replay its attack. | Good fit for individual props and discrete clips. The author configures pipeline inputs and colliders. Players can blend into a clip from the visible pose. Attack contact markers survive skipped frames and loops. Root motion remains open. |
| Run one combat encounter in three views | Seven packaged callback configurations each passed ten checkpoints and exercised four weapons. The deterministic movement route passed at 30, 60 and 120 Hz. | Strong integration with existing game simulation. These callback checks stub graphics. Image correctness and GPU frame time need the native reports. |
| Move 1,024 targets and trace 256 shots per tick | The arena’s indexed collider space returned the expected actor, hit fraction or miss for every query. With JIT off, three trials gave p95 of 1.28–1.32 ms for short sweeps and 4.18–4.30 ms for long lanes on the M3 Max. | Query length matters even with the same object and shot counts. A short-lane JIT-on trial reached 8.09 ms p95 while the other two were below 0.47 ms. Full gameplay adds AI, damage, rendering and memory costs. |

Run the first four tasks from `examples/3d/scene3d-yard` with `tua dev`. Press G to move the gate, Space to shoot, L to move the lift and Tab to change view. Click the green pickup. D sends the courier straight and R requests the shortest clear route. To repeat the numeric checks, run `tua build` and then `(cd build && lua ../check.lua)`. For model and animation scenarios use `scripts/check-scene3d-models.py`. The game repository contains the crowd fixture, raw trial values and native runner under `scripts/arena_survey` and `docs/performance/scene3d-renderer.md`.

## Where Godot changes the choice

| Requirement | Difference that matters to an author |
| --- | --- |
| Character and platform motion | Tua has capsule support, steps, slopes, stand-up clearance and explicit sweep results. Godot’s character body also exposes platform layers, floor snapping and platform departure policy. A game with elevators throughout its levels would repeatedly use those policies. [CharacterBody3D](https://docs.godotengine.org/en/stable/classes/class_characterbody3d.html) |
| Triggers and physics puzzles | Tua sphere monitors report entered and exited handles when polled. Godot areas track overlaps and emit entry and exit signals. Godot rigid bodies respond to forces, impulses and collisions. Scene3D’s placed boxes and kinematic characters cover a different set of tasks from toppling a stack of crates. [Area3D](https://docs.godotengine.org/en/stable/classes/class_area3d.html) · [RigidBody3D](https://docs.godotengine.org/en/stable/classes/class_rigidbody3d.html) |
| Enemy navigation | A sweep answers whether the next movement is blocked. Choosing a route around a closed gate or onto a bridge requires a graph or navigation mesh. Scene3D now searches authored waypoint connections with live capsule clearance. Godot offers AStar3D, navigation regions, links and agent avoidance. This is the most consequential gameplay gap if richer zombie pursuit becomes a requirement. [Godot 3D navigation](https://docs.godotengine.org/en/stable/tutorials/navigation/navigation_introduction_3d.html) |
| Animation and level authoring | Tua’s package pipeline and Lua instance controls are useful for repeatable code-authored assets. Godot’s import UI, inherited scenes, reusable PackedScenes and AnimationTree blend graphs shorten the path from an artist’s edited scene to a playable character. Tua's programmable-object design remains an exploration. [3D scene import](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_3d_scenes/index.html) · [PackedScene](https://docs.godotengine.org/en/stable/classes/class_packedscene.html) · [AnimationTree](https://docs.godotengine.org/en/stable/tutorials/animation/animation_tree.html) · [Tua exploration](programmable-objects.md) |
| Crowd graphics and lighting | Tua batches compatible billboards and instances repeated painted effects. Imported models share mesh resources, and skinned instances deform on the CPU. Godot provides GPU MultiMesh drawing for repeated mesh instances and a lighting stack with shadows and global illumination. Neither engine’s headline feature establishes the cost of this arena on the target Mac. [MultiMesh](https://docs.godotengine.org/en/stable/classes/class_multimesh.html) · [Lights and shadows](https://docs.godotengine.org/en/stable/tutorials/3d/lights_and_shadows.html) |

## Follow-up and scope

1. The freight yard selects a clear detour and recovers its direct link when the gate reopens. Arena ducks now choose a clear approach to either ramp when the player is on the bridge. Level geometry supplies reusable routes at load time, and each duck checks clearance from its current position when joining a route. The controller distinguishes the underpass from the deck at the same X/Z.
2. The yard checks standing, jumping, two simultaneous riders and a low ceiling. Angular platforms and departure velocity remain game-specific.
3. The yard now places a switch and gate from one typed factory. Two copies in one world respond independently to the same observer and can be removed separately. The factory owns the handles, the open state and the mapping from state to gate pose. An independent authoring session and a serialized editor workflow remain deferred.
4. Pose transitions are available. The actor example now counts contacts from gameplay-authored clip markers. Revisit root motion, dynamic lighting and general rigid-body physics when a game mechanic or art requirement needs them. For the current cutout arena, native frame budgets and repeatable visual parity have higher release value.

## Release status

The packaged pixel suite, replay, room-shader benchmark, Scene3D benchmark and renderer stress benchmark all received SIGABRT before generating fresh reports in the development session. LaunchServices also failed to open the installed app from this session. The archived software-OpenGL depth check and the headless tests provide narrower evidence. The Mac runner now captures archive hashes, renderer settings, hardware, power status and fresh reports in one directory. The approval to change the default remains with the game author. [Release gates and pending author observations](3d-support.md#remaining-release-work)
