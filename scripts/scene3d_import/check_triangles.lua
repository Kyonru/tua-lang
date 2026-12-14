-- Compare the effective triangles, including winding, normals and atlas coordinates.
local function noop() end
local triangles = {}
love = {
  graphics = {
    newImage = function()
      return {
        typeOf = function()
          return true
        end,
        setFilter = noop,
        setWrap = noop,
        setMipmapFilter = noop,
      }
    end,
    newMesh = function(_, rows)
      return {
        setTexture = noop,
        setVertexMap = function(_, indices)
          for i = 1, #indices, 3 do
            local triangle = {}
            for corner = 0, 2 do
              local fields = {}
              for j, value in ipairs(rows[indices[i + corner]]) do
                fields[j] = string.format("%.5f", math.abs(value) < 0.000005 and 0 or value)
              end
              triangle[corner + 1] = table.concat(fields, ",")
            end
            local keys = {}
            for j = 1, 3 do
              keys[j] =
                table.concat({ triangle[j], triangle[j % 3 + 1], triangle[(j + 1) % 3 + 1] }, "/")
            end
            table.sort(keys)
            triangles[#triangles + 1] = keys[1]
          end
        end,
      }
    end,
  },
}
require("generated.crate.model").load()
table.sort(triangles)
print(table.concat(triangles, "\n"))
