local Scene3D = require("tuascene3d")
local world = Scene3D.world({ lighting = "daylight", msaa = 4, shadowResolution = 2048 })
local mapSizes = {}
local function renderer()
  local g = {}
  local function object()
    return setmetatable({}, {
      __index = function(_, key)
        if key == "getDimensions" then
          return function()
            return 320, 200
          end
        end
        if key == "getWidth" then
          return function()
            return 320
          end
        end
        if key == "getHeight" then
          return function()
            return 200
          end
        end
        return function() end
      end,
    })
  end
  for _, key in ipairs({ "newCanvas", "newShader", "newImage", "newMesh" }) do
    g[key] = object
  end
  g.newCanvas = function(width, height, options)
    if width == 320 and height == 200 then
      assert(options.msaa == 4, "scene canvas must request the world sample count")
    elseif options.format == "rgba8" then
      assert(width == height, "shadow maps are square")
      assert(not options.msaa, "packed shadow depths must remain single-sampled")
      mapSizes[#mapSizes + 1] = width
    end
    return object()
  end
  setmetatable(g, {
    __index = function()
      return function() end
    end,
  })
  return {
    graphics = g,
    image = { newImageData = object },
    timer = {
      getTime = function()
        return 2
      end,
    },
  }
end
love = renderer()
local mesh = { buffer = love.graphics.newMesh(), extent = { x = 1, y = 1, z = 1 } }
local paint = { specular = { 1, 0.3, 0.01 } }
local rubber = {}
local car = { parts = { { mesh = mesh, material = paint }, { mesh = mesh, material = rubber } } }
local a = world:addModel(car, { position = { x = 1, y = 0, z = 5 } })
local b = world:addModel(car, { position = { x = 3, y = 0, z = 5 } })
local view = Scene3D.camera({ projection = "perspective", fovY = 1 })
view:setViewport(0, 0, 320, 200)
world:addBox({ center = { x = 0, y = -1, z = 5 }, size = { x = 15, y = 1, z = 15 } })
world:draw(view)
assert(world.sun.shadowUpdates == 1)
view:lookAt({ x = 2, y = 1, z = 0 }, { x = 0, y = 0, z = 4 })
world:draw(view)
assert(world.sun.shadowUpdates == 1)
assert(a.parts[1].mesh == b.parts[1].mesh and a.parts[2].material == rubber)
b:setPosition({ x = 4, y = 0, z = 5 })
assert(a.pose.position.x == 1)
world:draw(view)
assert(world.sun.shadowUpdates == 2)
world.sun:setDirection({ x = 0, y = -2, z = 0 })
world:draw(view)
assert(world.sun.light[2] == 1 and world.sun.shadowUpdates == 3)
world.sun:setColor({ 1, 0.7, 0.4 }, 0.8)
world:draw(view)
assert(world.sun.shadowUpdates == 3)
local pose = { position = { x = 4, y = 0, z = 5 }, scale = { x = 2, y = 1, z = 3 }, yaw = 1 }
b:setTransform(pose)
world:draw(view)
assert(world.sun.shadowUpdates == 4 and b.pose.yaw == 1 and b.scale[3] == 3)
assert(a.pose.yaw == 0 and a.scale[1] == 1 and a.parts[1].mesh == b.parts[1].mesh)
b:setTransform(pose)
pose.scale.z = 0
assert(not pcall(b.setTransform, b, pose))
world:draw(view)
assert(b.scale[3] == 3 and world.sun.shadowUpdates == 4)
b:setTransform({ position = pose.position })
assert(b.pose.yaw == 0 and b.scale[3] == 1)
world:remove(b)
world:draw(view)
assert(world.sun.shadowUpdates == 5 and not pcall(b.setPosition, b, { x = 0, y = 0, z = 0 }))
assert(not pcall(b.setTransform, b, { position = { x = 0, y = 0, z = 0 } }))
local lamp = { position = { x = 1, y = 2, z = 3 }, color = { 1, 0.5, 0.1 }, range = 8 }
world:setPointLights({ lamp })
world:draw(view)
assert(world.sun.pointShaders[1] and world.sun.shadowUpdates == 5)
lamp.range = 0
assert(not pcall(world.setPointLights, world, { lamp }))
assert(world.sun.pointPositions[1][4] == 8)
world:setPointLights({})
world:draw(view)
assert(world.sun.shadowUpdates == 5)
view:setFog({ startDepth = 5, endDepth = 27, near = { 1, 0.6, 0.4, 0 },
  middle = { 1, 0.6, 0.4, 0.5 }, far = { 1, 0.6, 0.4, 1 } })
world:draw(view)
assert(world.sun.pointShaders.fog0 and world.sun.shadowUpdates == 5)
lamp.range = 8
world:setPointLights({ lamp })
world:draw(view)
assert(world.sun.pointShaders.fog1 and world.sun.shadowUpdates == 5)
assert(#mapSizes == 1 and mapSizes[1] == 2048, "expected configured shadow map size")

-- A placement that casts no shadow leaves the map valid when it moves.
local walker = world:addModel(car, { position = { x = 0, y = 0, z = 6 } })
world:draw(view)
assert(world.sun.shadowUpdates == 6)
walker:setCastShadow(false)
world:draw(view)
assert(world.sun.shadowUpdates == 7, "dropping a caster redraws once")
walker:setPosition({ x = 1, y = 0, z = 6 })
walker:setTransform({ position = { x = 2, y = 0, z = 6 }, yaw = 1 })
world:draw(view)
assert(world.sun.shadowUpdates == 7, "a non-casting placement moves freely")
walker:setCastShadow(false)
world:draw(view)
assert(world.sun.shadowUpdates == 7)
local quiet = { parts = { { mesh = mesh, material = { castShadow = false } } } }
local marker = world:addModel(quiet, { position = { x = 0, y = 0, z = 4 } })
marker:setPosition({ x = 1, y = 0, z = 4 })
marker:setCastShadow(true)
world:remove(marker)
world:draw(view)
assert(world.sun.shadowUpdates == 7, "parts without castShadow never touch the map")
walker:setCastShadow(true)
world:draw(view)
assert(world.sun.shadowUpdates == 8)
assert(not pcall(walker.setCastShadow, walker, "yes"))

-- Shadow settings: the filter is a uniform, while size and on/off redraw.
local settings = world.sun:getShadows()
assert(settings.enabled and settings.resolution == 2048 and settings.filter == "soft")
world.sun:setShadows({ filter = "hard" })
world:draw(view)
assert(world.sun.shadowUpdates == 8 and world.sun:filterValue() == 1)
world.sun:setShadows({ resolution = 512 })
world:draw(view)
assert(world.sun.shadowUpdates == 9 and mapSizes[2] == 512)
world.sun:setShadows({ resolution = 512, filter = "hard", enabled = true })
world:draw(view)
assert(world.sun.shadowUpdates == 9 and #mapSizes == 2)
world.sun:setShadows({ enabled = false })
world:draw(view)
assert(world.sun.map == nil and world.sun:filterValue() == 0)
walker:setPosition({ x = 3, y = 0, z = 6 })
world.sun:setDirection({ x = 0.2, y = -1, z = 0 })
world:draw(view)
assert(world.sun.shadowUpdates == 9, "no shadow passes while shadows are off")
world.sun:setShadows({ enabled = true })
world:draw(view)
assert(world.sun.shadowUpdates == 10 and mapSizes[3] == 512)
settings = world.sun:getShadows()
assert(settings.enabled and settings.resolution == 512 and settings.filter == "hard")
assert(not pcall(world.sun.setShadows, world.sun, { filter = "blurry" }))
assert(not pcall(world.sun.setShadows, world.sun, { resolution = 0 }))
assert(not pcall(world.sun.setShadows, world.sun, { enabled = 1 }))
assert(world.sun:getShadows().resolution == 512)
world:release()
print("Two shared car instances, independent movement, sun rotation, and shadow caching passed")
