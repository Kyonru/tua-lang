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

function Model:draw(frame, pose, material)
  assert(self.meshes, "model was released")
  for _, mesh in ipairs(self.meshes) do
    frame:mesh(mesh, pose, material)
  end
end

local function uploadPacked(prefix, part, image)
  local vertices = love.filesystem.newFileData(prefix .. part.vertices)
  local indices, buffer
  local ok, result = pcall(function()
    indices = love.filesystem.newFileData(prefix .. part.indices)
    buffer = love.graphics.newMesh(scene._meshFormat, vertices, "triangles", "static")
    buffer:setVertexMap(indices, part.indexType)
    buffer:setTexture(image)
    local extent = {}
    for i, axis in ipairs({ "x", "y", "z" }) do
      extent[axis] = math.max(math.abs(part.minimum[i]), math.abs(part.maximum[i]))
    end
    local mesh = scene.adoptMesh(buffer, extent)
    mesh.opaque = part.opaque
    return mesh
  end)
  vertices:release()
  if indices then indices:release() end
  if not ok then
    if buffer then buffer:release() end
    error(result, 0)
  end
  return result
end

local function load(prefix, textures, primitives, rig, packed)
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
      if packed then
        model.meshes[i] = uploadPacked(prefix, part, model.images[part.texture])
        for j, axis in ipairs({ "x", "y", "z" }) do
          model.minimum[axis] = math.min(model.minimum[axis], part.minimum[j])
          model.maximum[axis] = math.max(model.maximum[axis], part.maximum[j])
        end
      else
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
        if not rig then
          local lo, hi = model.minimum, model.maximum
          for _, index in ipairs(part.indices) do
            local row = part.vertices[index]
            lo.x, lo.y, lo.z = math.min(lo.x, row[1]), math.min(lo.y, row[2]), math.min(lo.z, row[3])
            hi.x, hi.y, hi.z = math.max(hi.x, row[1]), math.max(hi.y, row[2]), math.max(hi.z, row[3])
          end
        end
      end
      model.meshes[i].color = part.tint
    end
  end)
  if not ok then
    model:release()
    error(message, 0)
  end
  return model
end

local function loadPackedV1(prefix, textures, primitives)
  return load(prefix, textures, primitives, nil, true)
end

return { load = load, loadPackedV1 = loadPackedV1 }
