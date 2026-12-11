-- Inert stock-host verification fixture. Never called by analysis.
local function stockRequire(name)
  if package.loaded[name] ~= nil or type(package.preload[name]) == "function" then
    return require(name)
  end
  return nil
end

local function describe(name, ...)
  local types = {}
  for i = 1, select("#", ...) do
    types[i] = type(select(i, ...))
  end
  print(name, select("#", ...), table.concat(types, ","))
end

local file = assert(io.tmpfile())
describe("file.write", file:write("hello\nworld"))
describe("file.flush", file:flush())
describe("file.seek", file:seek("set", 0))
describe("file.read", file:read("*l"))
describe("file.read.number", file:read("*n"))
file:seek("set", 0)
local supportsLineEnd, line = pcall(function()
  return file:read("*L")
end)
assert(supportsLineEnd == (jit ~= nil))
describe("file.read.lineEnd", supportsLineEnd, line)
describe("file.close", file:close())
describe("debug.setmetatable", debug.setmetatable({}, {}))
describe("collectgarbage.count", collectgarbage("count"))
local supportsRunning, running = pcall(collectgarbage, "isrunning")
assert(supportsRunning == (jit ~= nil))
describe("collectgarbage.isrunning", supportsRunning, running)
-- Compiles an inert chunk, never calls the result.
local supportsString, chunk = pcall(load, "return true")
assert(supportsString == (jit ~= nil))
describe("load.string", supportsString, chunk)

local bitObject = stockRequire("bit")
if bitObject then
  assert(bitObject == bit)
  assert(bitObject.band(7, 3) == 3)
  describe("bit.tohex", bitObject.tohex(3))
end
local jitObject = stockRequire("jit")
if jitObject then
  assert(jitObject == jit)
  assert(type(jitObject.opt.start) == "function")
  describe("jit.status", jitObject.status())
end
local ffi = stockRequire("ffi")
if ffi then
  -- Harmless type introspection only; no native memory/symbol operations.
  describe("ffi.abi", ffi.abi("64bit"))
  describe("ffi.sizeof", ffi.sizeof("int"))
  describe("ffi.alignof", ffi.alignof("int"))
  describe("ffi.errno", ffi.errno())
  local info = ffi.typeinfo(1)
  assert(type(info) == "table")
  assert(type(info.info) == "number")
  describe("ffi.typeinfo", info)
end

assert(table.new == nil)
assert(table.clear == nil)
local new = stockRequire("table.new")
local clear = stockRequire("table.clear")
if new and clear then
  local a = new(4, 0)
  local b = new(0, 4)
  a[1] = 7
  b.hp = 9
  assert(a ~= b and a[1] == 7 and b.hp == 9)
  clear(a)
  assert(next(a) == nil and b.hp == 9)
  describe("table.new.clear", a, b)
end

assert(string.buffer == nil)
local buffer = stockRequire("string.buffer")
if buffer then
  local value = buffer.new({
    dict = { "x", false },
    metatable = { {}, false },
  })
  local methods = {
    "reset",
    "free",
    "put",
    "putf",
    "putcdata",
    "set",
    "reserve",
    "commit",
    "skip",
    "get",
    "tostring",
    "ref",
    "encode",
    "decode",
  }
  for _, name in ipairs(methods) do
    assert(type(value[name]) == "function", name)
  end
  assert(value:put("abc", 12) == value)
  describe("buffer.length", #value)
  assert(select("#", value:get(1, 2)) == 2)
  describe("buffer.get.pack", value:get(1, 2))
  assert(select("#", value:get()) == 1)
  describe("buffer.tostring", value:tostring())
  describe("buffer.encode", buffer.encode({ x = 1 }))
  local decoded = buffer.decode(buffer.encode({ x = 1 }))
  assert(decoded.x == 1)
  describe("buffer.decode", decoded)
end

assert(utf8 == nil)
local utf = stockRequire("utf8")
if utf then
  describe("utf8.char", utf.char(65))
  describe("utf8.offset.missing", utf.offset("x", 3))
  describe("utf8.len.invalid", utf.len("\255"))
  for position, code in utf.codes("abc") do
    assert(type(position) == "number" and type(code) == "number")
  end
end
print("STOCK CONTRACTS PASS")
