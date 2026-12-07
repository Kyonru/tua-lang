# Move a player and route an enemy in 3D

This is the completed [courtyard tutorial](../../../docs/tutorials/player-and-enemy-3d.md).
It uses procedural placements and painted characters. Install LÖVE 11 and use
a Tua CLI with experimental Scene3D support.

From this directory, run `tua check`, `tua build`, and `tua dev`.

| Control | Action |
| --- | --- |
| **WASD**, **mouse** | Move relative to the view and look around. |
| **Space**, **Tab** | Jump and switch between first and third person. |
| **G**, **B** | Toggle the gate and toggle the barricade on the detour. |
| **R**, **Esc** | Restart the enemy at spawn and quit. |

Follow the tan ramp onto the platform. Watch the red enemy travel through the
raised gate. Close the gate and press **R** for the detour. With the gate and
the barricade lowered, **R** leaves the enemy waiting at spawn.
