-- Run against the static crate archive. Extra primitives exercise off-center pivots.
local function noop() end
love = {
  graphics = {
    newImage = function()
      return {
        typeOf = function()
          return true
        end,
        setFilter = noop,
        setWrap = noop,
        release = noop,
      }
    end,
    newMesh = function()
      return { setTexture = noop, setVertexMap = noop, release = noop }
    end,
  },
}
local loader = require("tuascene3d_model")
local function triangle(x, y, z)
  return {
    texture = 1,
    vertices = {
      { x, y, z, 0, 0, 1, 0, 0 },
      { x + 2, y, z, 0, 0, 1, 1, 0 },
      { x, y + 2, z, 0, 0, 1, 0, 1 },
      { 999, 999, 999, 0, 0, 1, 1, 1 },
    },
    indices = { 1, 2, 3 },
  }
end
local textures = { { file = "fixture.png" } }
local model = loader.load("", textures, { triangle(2, -2, 1), triangle(4, 0, 3) })
local function equals(point, x, y, z)
  assert(point.x == x and point.y == y and point.z == z)
end
local bounds = model:bounds()
equals(bounds.min, 2, -2, 1)
equals(bounds.max, 6, 2, 3)
bounds.min.x = -100
local box = {
  center = { x = 10, y = 20, z = 30 },
  size = { x = 4, y = 12, z = 8 },
  scale = { x = 2, y = 1, z = 1 },
  yaw = math.pi / 2,
}
local pose = model:fitBox(box)
equals(pose.scale, 2, 3, 4)
equals(pose.position, 2, 20, 38)
assert(pose.yaw == box.yaw)
box.center.x = 0
equals(pose.position, 2, 20, 38)
local flat = loader.load("", textures, { triangle(2, -2, 1) })
assert(not pcall(flat.fitBox, flat, box))
box.size.z = 0
equals(flat:fitBox(box).scale, 4, 6, 1)
box.size.x = -1
assert(not pcall(flat.fitBox, flat, box))
model:release()
assert(not pcall(model.bounds, model) and not pcall(model.fitBox, model, box))
flat:release()
print("Static model bounds, asymmetric pivots, rotated box placement and flat meshes passed.")
