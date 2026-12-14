-- Inert development-only capability probe. Never called by the analyzer.
local function sortedKeys(value)
  local keys = {}
  for key in pairs(value) do
    if type(key) == "string" then
      keys[#keys + 1] = key
    end
  end
  table.sort(keys)
  return keys
end

local libraries = {
  "bit",
  "coroutine",
  "debug",
  "io",
  "jit",
  "math",
  "os",
  "package",
  "string",
  "table",
  "utf8",
}

print("VERSION\t" .. _VERSION)
if jit then
  print("JIT\t" .. jit.version)
end
if love then
  local major, minor, revision = love.getVersion()
  print("LOVE\t" .. table.concat({ major, minor, revision }, "."))
end

for _, name in ipairs(sortedKeys(_G)) do
  print("GLOBAL\t" .. name .. "\t" .. type(_G[name]))
end
for _, name in ipairs(libraries) do
  local library = _G[name]
  if type(library) == "table" then
    for _, member in ipairs(sortedKeys(library)) do
      print("MEMBER\t" .. name .. "\t" .. member .. "\t" .. type(library[member]))
    end
  end
end

-- These are the documented native/compatibility names, not arbitrary
-- project modules. The harness runs in an empty disposable directory with
-- the stock runtime's package search paths.
local modules = { "bit", "ffi", "jit", "string.buffer", "table.clear", "table.new", "utf8" }
for _, name in ipairs(modules) do
  local found, result = false, nil
  -- Never search ambient Lua/C paths for a library during this probe.
  if package.loaded[name] ~= nil or type(package.preload[name]) == "function" then
    found, result = pcall(require, name)
  end
  if found then
    print("REQUIRE\t" .. name .. "\t" .. type(result))
    if type(result) == "table" then
      for _, member in ipairs(sortedKeys(result)) do
        print("REQUIRE_MEMBER\t" .. name .. "\t" .. member .. "\t" .. type(result[member]))
      end
    end
  else
    print("UNAVAILABLE\t" .. name)
  end
end
