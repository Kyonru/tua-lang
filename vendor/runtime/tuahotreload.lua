--
-- tuahotreload: live code reloading for `tua dev`.
--
-- `tua dev` appends `require("tuahotreload").install()` to the generated
-- main.lua and rewrites `.tuahotreload` after every successful rebuild. This
-- module watches that file and, when it changes:
--
-- * reloads each loaded game module whose source changed, swapping its new
--   functions into the existing module table so code that already holds the
--   table, and objects whose metatable it is, use the new functions while
--   keeping their data;
-- * restarts the game when main.lua or conf.lua changed.
--
-- Errors raised by a reload, love.update, or love.draw are shown on screen
-- instead of ending the session; saving a fix resumes the game.
--
-- Copyright (c) 2026 Kyonru. MIT License, the same license as Tua.
--

local M = {}

local SIGNAL = ".tuahotreload"
local POLL_SECONDS = 0.2
local NOTICE_SECONDS = 2

-- Modules never reloaded.
local SKIP = {
  tuahotreload = true,
}

local tracked = {}
local entry_sources = {}
local generation = nil
local since_poll = 0
local notice, notice_left = nil, 0
local failure = nil
local failure_blocks = true
local shader_sources = {}
local callbacks = {}
local installed = false
local searchers_tracked = false

local function module_path(name)
  local base = (name:gsub("%.", "/"))
  if not love.filesystem.getInfo(base .. ".lua", "file") and love.filesystem.getInfo(base .. "/init.lua", "file") then
    return base .. "/init.lua"
  end
  return base .. ".lua"
end

local function read(path)
  if not love.filesystem.getInfo(path, "file") then
    return nil
  end
  return love.filesystem.read(path)
end

local function report(message, keep_running)
  -- A shader error keeps the game running, but must not resume callbacks
  -- that an earlier reload or runtime error paused.
  failure_blocks = not keep_running or (failure ~= nil and failure_blocks)
  failure = message
  print("[tua dev] " .. message)
end

local function announce(message)
  notice, notice_left = message, NOTICE_SECONDS
  print("[tua dev] " .. message)
end

-- Record the source of every loaded module that comes from the game.
local function track_loaded_modules()
  for name in pairs(package.loaded) do
    if type(name) == "string" and not tracked[name] and not SKIP[name] then
      local source = read(module_path(name))
      if source then
        tracked[name] = source
      end
    end
  end
end

-- Managed Dev sessions attach the exact compiler map to each loaded revision.
-- The short chunk name survives LuaJIT's truncated traceback source display.
local sent_maps = {}
local sent_count = 0
local function verified_revision_name(path, source)
  if os.getenv("TUA_DEV_SOURCE_MAPS") ~= "1" or not love.data then
    return "@" .. path
  end
  local map = read(path .. ".map.json")
  if not map or #map > 524288 then
    return "@" .. path
  end
  local function hash(value)
    return love.data.encode("string", "hex", love.data.hash("sha256", value))
  end
  -- Reject a map copied before or after the Lua file it describes.
  if map:match('"generatedHash"%s*:%s*"([0-9a-f]+)"') ~= hash(source) then
    return "@" .. path
  end
  local id = hash(map):sub(1, 32)
  if not sent_maps[id] then
    local encoded = love.data.encode("string", "base64", map)
    local count = math.ceil(#encoded / 8192)
    local ok = pcall(function()
      for index = 1, count do
        local part = encoded:sub((index - 1) * 8192 + 1, index * 8192)
        io.stdout:write("[tua-dev-map:v1] ", id, " ", index, "/", count, " ", part, "\n")
      end
      io.stdout:flush()
    end)
    if not ok then
      return "@" .. path
    end
    if sent_count >= 256 then
      sent_maps = {}
      sent_count = 0
    end
    sent_maps[id] = true
    sent_count = sent_count + 1
  end
  return "@tua-rev-" .. id .. ".lua"
end

local function revision_name(path, source)
  local ok, name = pcall(verified_revision_name, path, source)
  return ok and name or "@" .. path
end

-- Observe the existing Lua searchers so even a require captured before install
-- records modules loaded later. Keep searcher order, loader arguments and
-- non-game loaders intact.
local function track_searchers()
  if searchers_tracked then return end
  searchers_tracked = true
  local searchers = package.loaders or package.searchers
  for index, searcher in ipairs(searchers) do
    searchers[index] = function(name)
      local loader, extra = searcher(name)
      if type(loader) ~= "function" or SKIP[name] then
        return loader, extra
      end
      local info = debug.getinfo(loader, "S")
      if info.source:sub(1, 1) ~= "@" then
        return loader, extra
      end
      local path = module_path(name)
      if info.source ~= "@" .. path then
        return loader, extra
      end
      local source = read(path)
      if not source then
        return loader, extra
      end
      local name_for_chunk = revision_name(path, source)
      if name_for_chunk ~= "@" .. path then
        local revised = loadstring(source, name_for_chunk)
        if revised then
          if setfenv and getfenv then
            setfenv(revised, getfenv(loader))
          end
          loader = revised
        end
      end
      return function(...)
        local result = loader(...)
        tracked[name] = source
        return result
      end, extra
    end
  end
end

-- The signal is data, never Lua code. Paths are hex-encoded by the CLI.
local function shader_dependencies(signal)
  local result = {}
  local function decode(value)
    if #value % 2 ~= 0 or value:find("[^0-9a-f]") then return nil end
    return (value:gsub("..", function(pair) return string.char(tonumber(pair, 16)) end))
  end
  for shader, module in (signal or ""):gmatch("shader\t([0-9a-f]+)\t([0-9a-f]+)\n") do
    shader, module = decode(shader), decode(module)
    if shader and module then
      result[shader] = result[shader] or {}
      result[shader][module] = true
    end
  end
  return result
end

local function changed_shaders(signal)
  local forced, sources = {}, {}
  local loaded = {}
  for name in pairs(tracked) do loaded[module_path(name)] = true end
  for path in pairs(entry_sources) do loaded[path] = true end
  for path, modules in pairs(shader_dependencies(signal)) do
    local source = read(path)
    sources[path] = source
    if source ~= shader_sources[path] then
      local needed = false
      for module in pairs(modules) do
        if loaded[module] then needed = true; forced[module] = true end
      end
      if needed then
        local ok, shader = pcall(function()
          assert(source, "shader file missing: " .. path)
          return love.graphics.newShader(source)
        end)
        if not ok then
          report(path .. ": " .. tostring(shader), true)
          return nil
        end
        if shader.release then shader:release() end
      end
    end
  end
  return forced, sources
end

local function is_shader(value)
  if type(value) ~= "userdata" and type(value) ~= "table" then return false end
  local ok, result = pcall(function() return type(value.typeOf) == "function" and value:typeOf("Shader") end)
  return ok and result
end

-- Copy `new` into `old`: functions and new keys are replaced or added, data
-- already in `old` is kept, and nested tables are updated in place.
local function swap(old, new, seen)
  if seen[old] then
    return
  end
  seen[old] = true
  for key, value in pairs(new) do
    local current = rawget(old, key)
    if is_shader(value) and is_shader(current) then
      rawset(old, key, value)
    elseif type(value) == "table" and type(current) == "table" then
      swap(current, value, seen)
    elseif type(value) == "function" or current == nil then
      rawset(old, key, value)
    end
  end
  local old_meta, new_meta = getmetatable(old), getmetatable(new)
  if type(old_meta) == "table" and type(new_meta) == "table" and old_meta ~= new_meta then
    swap(old_meta, new_meta, seen)
  end
end

-- Match nested exported tables before rebinding closures. Constructors for an
-- exported class must capture the preserved class table, including objects
-- created between successive reloads.
local function table_replacements(old, new, replacements)
  if replacements[new] then return end
  replacements[new] = old
  for key, value in pairs(new) do
    local current = rawget(old, key)
    if type(value) == "table" and type(current) == "table"
      and not is_shader(value) then
      table_replacements(current, value, replacements)
    end
  end
  local old_meta, new_meta = getmetatable(old), getmetatable(new)
  if type(old_meta) == "table" and type(new_meta) == "table" then
    table_replacements(old_meta, new_meta, replacements)
  end
end

local function rebind_module_upvalues(value, replacements, seen)
  local kind = type(value)
  if kind == "function" then
    if seen[value] then return end
    seen[value] = true
    local index = 1
    while true do
      local name, upvalue = debug.getupvalue(value, index)
      if not name then break end
      local replacement = replacements[upvalue]
      if replacement then
        debug.setupvalue(value, index, replacement)
      elseif type(upvalue) == "function" then
        -- Private helpers can capture a class/module table even when the
        -- exported function only captures the helper. Do not traverse arbitrary
        -- upvalue tables (notably _ENV and imported module state).
        rebind_module_upvalues(upvalue, replacements, seen)
      end
      index = index + 1
    end
    return
  end
  if kind ~= "table" or seen[value] then return end
  seen[value] = true
  for key, nested in pairs(value) do
    rebind_module_upvalues(key, replacements, seen)
    rebind_module_upvalues(nested, replacements, seen)
  end
  rebind_module_upvalues(getmetatable(value), replacements, seen)
end

local function reload(name, source)
  local chunk, load_error = loadstring(source, revision_name(module_path(name), source))
  if not chunk then
    report(load_error)
    return false
  end
  local ok, result = pcall(chunk, name)
  if not ok then
    report(tostring(result))
    return false
  end
  local old = package.loaded[name]
  if type(old) == "table" and type(result) == "table" then
    local replacements = {}
    table_replacements(old, result, replacements)
    rebind_module_upvalues(result, replacements, {})
    swap(old, result, {})
  elseif result ~= nil then
    package.loaded[name] = result
  end
  return true
end

local function poll()
  local current = read(SIGNAL)
  if current == nil or current == generation then
    return
  end
  generation = current
  local revision = current:match("^(%d+)\n")
  if revision then print("[tua dev] applying source generation " .. revision) end
  track_loaded_modules()
  local forced, sources = changed_shaders(current)
  if not forced then return end

  for path, source in pairs(entry_sources) do
    if (read(path) or false) ~= source or forced[path] then
      print("[tua dev] " .. path .. " changed; restarting")
      love.event.quit("restart")
      return
    end
  end

  local reloaded = {}
  local all_ok = true
  for name, source in pairs(tracked) do
    local latest = read(module_path(name))
    if latest and (latest ~= source or forced[module_path(name)]) then
      if reload(name, latest) then
        tracked[name] = latest
        reloaded[#reloaded + 1] = name
      else
        all_ok = false
      end
    end
  end
  track_loaded_modules()

  local assets = package.loaded.tuaassets
  if assets and assets._refreshAll then
    local ok, refreshed, message = pcall(assets._refreshAll)
    if not ok or not refreshed then
      report("asset reload: " .. tostring(ok and message or refreshed), true)
      all_ok = false
    end
  end

  if all_ok then shader_sources = sources end
  if all_ok and (#reloaded > 0 or not failure_blocks) then
    failure = nil
    table.sort(reloaded)
    announce("reloaded " .. table.concat(reloaded, ", "))
  end
end

local function call(name, ...)
  local callback = callbacks[name]
  if not callback or (failure and failure_blocks) then
    return
  end
  local ok, message = xpcall(callback, debug.traceback, ...)
  if not ok then
    report(message)
  end
end

local function draw_overlay()
  if not (failure or notice) then
    return
  end
  local graphics = love.graphics
  graphics.push("all")
  graphics.origin()
  local width = graphics.getWidth()
  if failure then
    local font = graphics.getFont()
    local _, lines = font:getWrap(failure, width - 16)
    graphics.setColor(0.35, 0, 0, 0.9)
    graphics.rectangle("fill", 0, 0, width, #lines * font:getHeight() + 16)
    graphics.setColor(1, 1, 1, 1)
    graphics.printf(failure, 8, 8, width - 16)
  else
    graphics.setColor(0, 0, 0, 0.6)
    graphics.rectangle("fill", 0, 0, width, 24)
    graphics.setColor(1, 1, 1, 1)
    graphics.print(notice, 8, 5)
  end
  graphics.pop()
end

-- Route love.update and love.draw through hot-reload wrappers that survive
-- the game assigning new callbacks later.
local function wrap_callbacks()
  local wrappers = {
    update = function(dt)
      since_poll = since_poll + dt
      if since_poll >= POLL_SECONDS then
        since_poll = 0
        poll()
      end
      if notice then
        notice_left = notice_left - dt
        if notice_left <= 0 then
          notice = nil
        end
      end
      call("update", dt)
    end,
    draw = function()
      call("draw")
      draw_overlay()
    end,
  }
  for name in pairs(wrappers) do
    callbacks[name] = rawget(love, name)
    rawset(love, name, nil)
  end
  setmetatable(love, {
    __index = function(_, key)
      return wrappers[key]
    end,
    __newindex = function(table, key, value)
      if wrappers[key] then
        callbacks[key] = value
      else
        rawset(table, key, value)
      end
    end,
  })
end

function M.prepare()
  if os.getenv("TUA_DEV_SOURCE_MAPS") == "1" then
    track_searchers()
  end
end

function M.install()
  if installed then
    return
  end
  installed = true
  entry_sources["main.lua"] = read("main.lua") or false
  entry_sources["conf.lua"] = read("conf.lua") or false
  generation = read(SIGNAL)
  for path in pairs(shader_dependencies(generation)) do shader_sources[path] = read(path) end
  track_loaded_modules()
  track_searchers()
  if getmetatable(love) == nil then
    wrap_callbacks()
  end
  print("[tua dev] hot reload is watching for rebuilds")
end

return M
