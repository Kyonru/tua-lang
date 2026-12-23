# Move a player and route an enemy in 3D

This is the completed [courtyard tutorial](../../../docs/tutorials/courtyard-3d/index.md).
It uses procedural placements, a painted player, and a static crate and animated
enemy from [Kenney's Prototype Kit](models/README.md). Install LÖVE 11, Python 3.9
or later for the asset importer, and a Tua CLI with experimental Scene3D support.

From this directory, run `tua check`, `tua build`, and `tua dev`.

The [input bindings](src/main.tua) map movement to the camera and
forward keyboard events so even a short tap of Space triggers a jump.

| Control | Action |
| --- | --- |
| **WASD**, **mouse** | Move relative to the view and look around. |
| **Space**, **Tab** | Jump and switch between first and third person. |
| **G**, **B** | Toggle the gate and toggle the barricade on the detour. |
| **R**, **Esc** | Restart the enemy at spawn and quit. |

Follow the tan ramp onto the platform. The textured crate on the left blocks
movement. Watch the animated enemy travel through the
raised gate. Close the gate and press **R** for the detour. With the gate and
the barricade lowered, **R** leaves the enemy waiting at spawn.
