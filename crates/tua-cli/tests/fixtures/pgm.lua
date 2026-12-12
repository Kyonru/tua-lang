local pgm = require("tuapgm")
local function rejects(bytes)
  assert(not pcall(pgm.decode, bytes))
end

local text = "P2\r\n# values\r\n3 2 65535\n0 9 10 # last row\n35 256 65535"
local raster = pgm.decode(text)
assert(raster.width == 3 and raster.height == 2 and raster.maxValue == 65535)
assert(raster:get(2, 1) == 65535 and raster:get(0, 1) == 35)
assert(not pcall(raster.get, raster, 3, 0))
assert(not pcall(raster.get, raster, 0.5, 0))
assert(not pcall(raster.get, raster, 0, -1))
local raw = pgm.decode("P5\n3 1\n255\n" .. string.char(35, 10, 32))
assert(raw:get(0, 0) == 35 and raw:get(1, 0) == 10 and raw:get(2, 0) == 32)
assert(pgm.decode("P5\n1 1\n255\r\n"):get(0, 0) == 10)
local wide = pgm.decode("P5\r\n2 1\r\n65535\r\n" .. string.char(1, 0, 171, 205))
assert(wide:get(0, 0) == 256 and wide:get(1, 0) == 43981)
for _, bytes in ipairs({
  "P3 1 1 1 1",
  "P2 0 1 1",
  "P2 1 1 65536 1",
  "P2 2 1 255 0",
  "P2 1 1 1 2",
  "P2 1 1 1 -1",
  "P2 1 1 1 1 0",
  "P5 1 1 65535\nA",
  "P5 1 1 1\nAB",
  "P5 1 1 1\nA",
}) do
  rejects(bytes)
end
