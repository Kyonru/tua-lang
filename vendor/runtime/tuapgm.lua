-- One portable graymap, with raw integer samples in file order.
---@class PGMRaster
---@field width number
---@field height number
---@field maxValue number
---@field get fun(self: PGMRaster, column: number, row: number): number

---@param bytes string
---@return PGMRaster
local function decode(bytes)
  assert(type(bytes) == "string", "PGM.decode expects a string of bytes")
  local pos = 1
  local function skip()
    while true do
      local start = bytes:find("[^%s]", pos)
      if not start then
        pos = #bytes + 1
        return
      end
      if bytes:byte(start) ~= 35 then
        pos = start
        return
      end
      pos = bytes:find("[\r\n]", start + 1) or #bytes + 1
    end
  end
  local function integer(label)
    skip()
    local first, last = bytes:find("^%d+", pos)
    assert(first, "PGM: expected " .. label)
    local n = tonumber(bytes:sub(first, last))
    pos = last + 1
    assert(pos > #bytes or bytes:sub(pos, pos):match("[%s#]"), "PGM: invalid " .. label)
    return n
  end
  local magic = bytes:sub(1, 2)
  assert((magic == "P2" or magic == "P5") and bytes:sub(3, 3):match("[%s#]"), "PGM: invalid header")
  pos = 3
  local width, height, maxValue = integer("width"), integer("height"), integer("maximum")
  assert(
    width > 0 and height > 0 and maxValue > 0 and maxValue <= 65535,
    "PGM: invalid dimensions or maximum"
  )
  assert(width <= #bytes / height, "PGM: raster truncated")
  local count = width * height
  local samples = {}
  if magic == "P5" then
    if bytes:byte(pos) == 35 then
      pos = bytes:find("[\r\n]", pos + 1) or #bytes + 1
    end
    assert(bytes:sub(pos, pos):match("%s"), "PGM: missing binary separator")
    local size = maxValue < 256 and 1 or 2
    if bytes:sub(pos, pos + 1) == "\r\n" and #bytes - pos == count * size + 1 then
      pos = pos + 1
    end
    assert(#bytes - pos == count * size, "PGM: incorrect binary raster length")
    for i = 1, count do
      local value = bytes:byte(pos + 1)
      if size == 2 then
        value = value * 256 + bytes:byte(pos + 2)
      end
      assert(value <= maxValue, "PGM: sample exceeds maximum")
      samples[i] = value
      pos = pos + size
    end
  else
    for i = 1, count do
      local value = integer("sample")
      assert(value <= maxValue, "PGM: sample exceeds maximum")
      samples[i] = value
    end
    skip()
    assert(pos > #bytes, "PGM: trailing samples")
  end
  local function get(_, column, row)
    assert(
      type(column) == "number"
        and column >= 0
        and column < width
        and column == math.floor(column)
        and type(row) == "number"
        and row >= 0
        and row < height
        and row == math.floor(row),
      "PGM: coordinates outside raster"
    )
    return samples[row * width + column + 1]
  end
  return { width = width, height = height, maxValue = maxValue, get = get }
end

return { decode = decode }
