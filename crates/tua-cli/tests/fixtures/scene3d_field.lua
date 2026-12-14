local scene = require("tuascene3d")
local noop = function() end
local draws, releases, uploads = 0, 0, 0
local meshMeta = {
  setVertexMap = function(_, indices)
    assert(#indices == 18)
  end,
  release = function()
    releases = releases + 1
  end,
}
local graphics = {
  newMesh = function(_, vertices, mode, usage)
    assert(#vertices == 12 and mode == "triangles" and usage == "static")
    uploads = uploads + 1
    return setmetatable({}, { __index = meshMeta })
  end,
  newShader = function()
    return { send = noop, sendColor = noop, release = noop }
  end,
  draw = function(mesh)
    assert(mesh.release == meshMeta.release)
    draws = draws + 1
  end,
}
love = {
  math = {
    newRandomGenerator = function()
      return {
        random = function()
          return 0.5
        end,
      }
    end,
  },
  graphics = setmetatable(graphics, {
    __index = function()
      return noop
    end,
  }),
}
local canvas = {
  typeOf = function(_, kind)
    return kind == "Canvas"
  end,
  getWidth = function()
    return 32
  end,
  getHeight = function()
    return 32
  end,
}
local world = scene.world({ particleLimit = 4 })
local eye = { x = 0, y = 0, z = 0 }
local center = { x = 0, y = 0, z = 3 }
local spec = { position = center, count = 3, lifetime = 2, size = 0.1 }
local field = world:addParticleField(spec)
assert(not pcall(world.addParticleField, world, spec))
local camera = scene.camera({ projection = "orthographic", span = 4 })
camera:setViewport(0, 0, 32, 32)
camera:lookAt(eye, center)
world:updateParticles(2.25)
assert(field.time == 0.25 and uploads == 1)
world:draw(camera, "solid", nil, canvas)
assert(draws == 1)
camera:setFog({
  startDepth = 1,
  endDepth = 8,
  near = { 1, 1, 1, 0 },
  middle = { 1, 1, 1, 0.5 },
  far = { 1, 1, 1, 1 },
})
world:draw(camera, "solid", nil, canvas)
assert(draws == 2 and uploads == 1)
field:setPosition({ x = 100, y = 0, z = 3 })
world:draw(camera, "solid", nil, canvas)
assert(draws == 2)
field:release()
field:release()
assert(releases == 1 and world.fieldCount == 0)
world:addParticleField(spec)
world:release()
assert(releases == 2 and not pcall(field.setPosition, field, center))
