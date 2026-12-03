-- Runtime companion to the build-time model importer. Source files and decoders stay on the build host.
local scene = require("tuascene3d")
local Model = {}
Model.__index = Model

function Model:release()
  if self.meshes then
    for _, mesh in ipairs(self.meshes) do
      mesh:release()
    end
    for _, image in ipairs(self.images) do
      image:release()
    end
    self.meshes, self.images = nil, nil
  end
end

function Model:bounds()
  assert(self.meshes, "model was released")
  local lo, hi = self.minimum, self.maximum
  return { min = { x = lo.x, y = lo.y, z = lo.z }, max = { x = hi.x, y = hi.y, z = hi.z } }
end

function Model:fitBox(box)
  assert(self.meshes, "model was released")
  return scene._fitModelBox(self.minimum, self.maximum, box)
end

function Model:draw(frame, pose)
  assert(self.meshes, "model was released")
  for _, mesh in ipairs(self.meshes) do
    frame:mesh(mesh, pose)
  end
end

local function load(prefix, textures, primitives, rig)
  local model = setmetatable({ images = {}, meshes = {} }, Model)
  if not rig then
    model.minimum = { x = math.huge, y = math.huge, z = math.huge }
    model.maximum = { x = -math.huge, y = -math.huge, z = -math.huge }
  end
  local ok, message = pcall(function()
    for i, t in ipairs(textures) do
      local image = love.graphics.newImage(prefix .. t.file, { mipmaps = t.mipmap ~= nil })
      model.images[i] = image
      image:setFilter(t.min, t.mag)
      image:setWrap(t.s, t.t)
      if t.mipmap then
        image:setMipmapFilter(t.mipmap)
      end
    end
    for i, part in ipairs(primitives) do
      local vertices = {}
      for j, row in ipairs(part.vertices) do
        vertices[j] = {
          position = { x = row[1], y = row[2], z = row[3] },
          normal = { x = row[4], y = row[5], z = row[6] },
          u = row[7],
          v = row[8],
        }
      end
      model.meshes[i] = scene.indexedMesh(
        model.images[part.texture],
        vertices,
        part.indices,
        part.opaque,
        rig and rig.parts[i].skin ~= nil
      )
      model.meshes[i].color = part.tint
      if not rig then
        local lo, hi = model.minimum, model.maximum
        for _, index in ipairs(part.indices) do
          local row = part.vertices[index]
          lo.x, lo.y, lo.z = math.min(lo.x, row[1]), math.min(lo.y, row[2]), math.min(lo.z, row[3])
          hi.x, hi.y, hi.z = math.max(hi.x, row[1]), math.max(hi.y, row[2]), math.max(hi.z, row[3])
        end
      end
    end
  end)
  if not ok then
    model:release()
    error(message, 0)
  end
  return model
end

return { load = load }
