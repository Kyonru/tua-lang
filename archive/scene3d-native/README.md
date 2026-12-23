# Scene3D native acceleration records

These are the records of a December 2026 experiment that compared Scene3D's
Lua skin deformation and capsule collision with C++ versions called through
LuaJIT's FFI. It did not change Tua: the default Scene3D runtime stays in
Lua. The [experimental 3D guide](../../docs/experimental-3d/index.md)
describes the current implementation.

- [Experiment record](native-acceleration.md) covers the method, the timed
  results on macOS, the interactive lab, the run on an RG35XX Plus handheld
  and the recommendation.

The experiment's code is on the local branch `experiment/scene3d-native` at
revision `e692ff47475ddc0e532763d0c954704100bb1fb7`, which starts from
`0bde50fc181a1e96fc07a83df57c91ab914f7384`. Its scripts live under
`scripts/scene3d_native/` in that revision, and the commands in the record
run from a checkout of it.

## What it found

- Skin deformation in C++ was 5 to 16 times faster than the Lua version,
  and its rendered output matched pixel for pixel.
- Uploading packed vertex data made drawing cheaper: at 64 animated
  characters with the JIT on, drawing fell from 5.75 ms to 1.55 ms. Deforming
  into FFI arrays in Lua was slower than the table version, so packed Lua
  lost overall.
- Capsule queries in C++ were 1.15 to 1.37 times faster, not enough to
  justify moving the collider out of Lua.
- With the JIT on, animation ran slower than with it off on the test Mac,
  and the animation code showed repeated trace aborts. That is a lead, not
  an established cause.
