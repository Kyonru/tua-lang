# Bridge placement exercise

Open this folder in the Tua editor. From this directory run `tua dev` with a Luau-enabled Tua compiler on your PATH (or use `../../../target/release/tua dev` from the local build). The starter shows a bridge with a crate on its deck. Edit `src/scene.tua` and save to reload. For a worked solution, follow [Place and pick your first crate](../../../docs/features/experimental-3d/scene3d.md#place-and-pick-your-first-crate).

Use the final box placement in `src/scene.tua` to position the crate in the middle of the bridge deck. Make it one world unit tall, one unit wide along the bridge span and two units long across it. Its base should rest on the deck.

Show that you can pick both the top and a vertical side of your crate, and that the passage directly underneath is still clear. In views **1** (bridge) and **3** (overhead), point at a surface to see the object, face name, hit position and outward normal. View **2** (underpass) aims a fixed ray through the middle of the opening.
