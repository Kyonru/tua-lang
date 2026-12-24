---
icon: lucide/waypoints
---

# Observe the unaided bridge exercise

**Status:** Deferred. The game author approved the placement API and requested clearer documentation. Resume this protocol when independent first-use feedback becomes a priority. The [worked guide](../../features/experimental-3d/scene3d.md) includes the solution for readers learning the API.

Prepare a clean participant project from the root of the Tua checkout. Use the Scene3D release binary built from the revision under test. These commands extract the committed starter, including when a previous participant’s crate is staged in the working tree, and preserve the relative links in its brief. Each run gets a new directory.

```sh
repo="$PWD"
session=$(mktemp -d)
git archive HEAD examples/3d/scene3d-bridge | tar -x -C "$session"
ln -s "$repo/docs" "$session/docs"
ln -s "$repo/target" "$session/target"
git rev-parse HEAD
git status --short
cd "$session/examples/3d/scene3d-bridge"
mkdir -p .vscode
printf '%s\n' '{"tua.server.path":"../../../target/release/tua"}' > .vscode/settings.json
../../../target/release/tua build
lua "$repo/scripts/check-bridge-placement.lua" starter
pwd
```

Record the revision and any local changes. Give a developer unfamiliar with Scene3D the printed project directory and its README. Keep this observer sheet separate.

Let the participant use the public guide and their editor. Ask them to narrate their first attempt. Capture the words they search for, their first completion prefix and expected item, which coordinate they treat as the base, and how they decide a pick hit the intended face. If they ask for a hint, record what blocked them before answering. Mark assisted steps separately. A missing compiler or failure to start the scene is a setup observation.

After the participant demonstrates the result, rebuild their actual source and check it:

```sh
../../../target/release/tua build
lua "$repo/scripts/check-bridge-placement.lua" placed
```

The check uses the emitted world’s public rays. It samples the deck, crate top and four side faces and checks the center passage. Watch the participant’s visual inspection too. Standing on the crate belongs to the character-controller milestone.

| Observation | Session notes |
| --- | --- |
| Participant background and elapsed time | |
| First edit, search and completion expectation | |
| Coordinate or placement guess and evidence used | |
| First failed attempt, diagnostic and recovery | |
| Top, side and underpass demonstration | |
| Hints requested and outcome of observer check | |
| Proposed change to names, defaults, editor hints or docs | |

Keep the original notes alongside any design decision. A passing automated check establishes the fixture’s geometry. A completed participant session supplies the usability evidence.

### Automated rehearsal

On the working tree based on `b8e82689`, the empty starter and a correctly placed crate both passed. Two deliberately incorrect placements built successfully and failed the geometry check as expected.

| Attempt | Observer result |
| --- | --- |
| Put the crate center at the deck surface | Top at 3.5, expected 4 world units |
| Swap the width and depth | Left face at −1, expected −0.5 world units |

A headless replay of the built example’s key and draw callbacks picked the top in overhead view (normal +Y), picked the right face in bridge view (normal +X), and reported a clear underpass in view 2. This exercised the camera and HUD with drawing stubbed. The participant’s visual check is recorded below.

### Participant feedback after the placement walkthrough

The participant described adding boxes as easy and reported that the HUD showed the correct normal. They needed an explanation to identify the face from that vector. After the HUD began naming the face beside the normal, the participant confirmed that it showed the correct face. The observer check on their built scene also passed for the crate top, all four sides and the clear underpass. The placement snippet had already been shared, so unaided discovery remains untested.

The participant subsequently approved the placement API and proceeding with ramps. Their next requests concerned rotation, scale and materials with outlines and dithering.
