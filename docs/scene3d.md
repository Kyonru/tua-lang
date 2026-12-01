# Experimental 3D boxes

Run `tua dev` from `examples/scene3d`. Move the pointer across the wireframe box to highlight it. The preview uses an orthographic camera. Its ray queries also work in plain Lua without a window.

In typed source, start with `local world = Scene3D.world()`. In Lua use `require("tuascene3d")`. Tua bundles the runtime when the project references it.

- **Place a box.** Call `world:addBox({ center = point, size = dimensions })`. All three axes use world units. Y points up, and size gives the full width, height and depth. The world copies the geometry and returns an identity handle.
- **Frame the scene.** Create `Scene3D.camera({ projection = "orthographic", span = 9 })`. The span is the visible vertical distance in world units. Call `camera:lookAt(eye, target)` and set the viewport in logical window pixels. At the default pose the camera looks along +Z with +X to its right.
- **Pick a surface.** Pass `camera:screenRay(x, y)` and a maximum world distance to `world:raycast`. A hit gives the instance handle, point, distance, normal, and an inside flag. A miss returns nil. Rays starting strictly inside hit at zero distance with a zero normal. Equal-distance hits select the first box added.
- **Draw the preview.** Call `world:draw(camera)` in `love.draw`. It draws wireframe edges in the current color and restores the graphics state. Picking uses solid box geometry, including face interiors.

This first preview supports static, axis-aligned boxes. Character movement, placement validation, perspective and depth-tested rendering are later milestones in the [3D plan](plans/3d-support.md).
