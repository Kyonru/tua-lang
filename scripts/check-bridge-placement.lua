-- Run from a built participant project. The observer owns this check.
local mode = arg[1]
assert(mode == "starter" or mode == "placed", "choose starter or placed")
package.path = "build/?.lua;" .. package.path
local scene = require("scene")

local function ray(x, y, z, dx, dy, dz)
  return scene.world:raycast({
    origin = { x = x, y = y, z = z },
    direction = { x = dx, y = dy, z = dz },
  }, 30)
end

local function close(actual, expected, message)
  assert(
    math.abs(actual - expected) < 0.005,
    string.format("%s: expected %.3f, got %.3f", message, expected, actual)
  )
end

local deck = assert(ray(2, 9, 0, 0, -1, 0), "missing deck beside crate")
assert(deck.instance == scene.deck and deck.normal.y == 1, "expected deck surface")
close(deck.point.y, 3, "deck elevation")
assert(ray(0, 1.25, -7, 0, 0, 1) == nil, "center underpass ray is blocked")
local top = assert(ray(0, 9, 0, 0, -1, 0), "nothing below the deck center")
if mode == "starter" then
  assert(top.instance == scene.deck, "starter already contains an object at the deck center")
else
  assert(top.instance ~= scene.deck and top.normal.y == 1, "crate top must be pickable")
  close(top.point.y, deck.point.y + 1, "crate top elevation")
  for _, probe in ipairs({
    { x = -3, z = 0, dx = 1, dz = 0, axis = "x", edge = -0.5 },
    { x = 3, z = 0, dx = -1, dz = 0, axis = "x", edge = 0.5 },
    { x = 0, z = -3, dx = 0, dz = 1, axis = "z", edge = -1 },
    { x = 0, z = 3, dx = 0, dz = -1, axis = "z", edge = 1 },
  }) do
    for _, y in ipairs({ deck.point.y + 0.005, top.point.y - 0.005 }) do
      local side = assert(ray(probe.x, y, probe.z, probe.dx, 0, probe.dz), "missing crate side")
      assert(side.instance == top.instance, "picked different objects for top and side")
      assert(
        side.normal.x == -probe.dx and side.normal.z == -probe.dz,
        "expected outward side normal"
      )
      close(side.point[probe.axis], probe.edge, "crate edge on " .. probe.axis)
    end
  end
end
print(mode .. " geometry and underpass checks passed")
