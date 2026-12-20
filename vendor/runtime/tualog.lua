-- Tua's optional, Lua 5.1-compatible game logger. The editor recognizes the
-- level and scope tags and maps the generated Lua call site back to Tua.

---@alias TuaLogLevel "trace"|"debug"|"info"|"warn"|"error"

---@class TuaLogFileOptions
---@field path string Relative path inside the LOVE save directory.
---@field bufferBytes? number Full-buffer size in bytes; 8192 by default.
---@field format? "text"|"jsonl" File format; text by default.
---@field maxBytes? number Rotate when the current log reaches this many bytes (16384 to 1073741824).
---@field maxFiles? number Maximum retained segments, including the current file (1 to 50; 3 by default with rotation).

---@class TuaLogScreenOptions
---@field lines? number Maximum visible messages from 1 to 50; 8 by default.
---@field maxBytes? number Maximum UTF-8 bytes per message from 64 to 2048; 512 by default.
---@field colors? boolean Color messages by level; true by default.
---@field timestamps? boolean Show local HH:MM:SS timestamps; true by default.

---@class TuaLogOptions
---@field console? boolean Print messages to standard output; true by default.
---@field file? TuaLogFileOptions Append messages to a buffered LOVE save file.
---@field screen? TuaLogScreenOptions Keep a bounded on-screen log overlay.

---@alias TuaLogFields table<string, any>

---@class TuaLogScope
---@field trace fun(message: any, ...: any) Log only when the level is trace.
---@field debug fun(message: any, ...: any) Log only when the level is debug or trace.
---@field info fun(message: any, ...: any) Write an informational message.
---@field warn fun(message: any, ...: any) Write a warning.
---@field error fun(message: any, ...: any) Write an error message; this does not throw.
---@field event fun(level: TuaLogLevel, name: string, fields?: TuaLogFields) Write a named event with searchable fields.
---@field isEnabled fun(level: TuaLogLevel): boolean Whether this level has an active destination.
---@class TuaLogger
---@field trace fun(message: any, ...: any)
---@field debug fun(message: any, ...: any)
---@field info fun(message: any, ...: any)
---@field warn fun(message: any, ...: any)
---@field error fun(message: any, ...: any)
---@field event fun(level: TuaLogLevel, name: string, fields?: TuaLogFields) Write a named event with searchable fields.
---@field isEnabled fun(level: TuaLogLevel): boolean Whether this level has an active destination.
---@field scope fun(name: string): TuaLogScope Create a logger with a filterable module name.
---@field setLevel fun(level: TuaLogLevel) Set the default minimum level.
---@field setScopeLevel fun(name: string, level?: TuaLogLevel) Override a scope minimum; omit level to inherit the default.
---@field configure fun(options: TuaLogOptions) Replace output destinations.
---@field flush fun() Flush a configured file sink.
---@field close fun() Flush and close a configured file sink.
---@field draw fun(x?: number, y?: number) Draw the configured on-screen log overlay.
---@field clearScreen fun() Clear retained on-screen messages.

local levels = { trace = 1, debug = 2, info = 3, warn = 4, error = 5 }
local environment_level = os and os.getenv and os.getenv("TUA_LOG_LEVEL")
local minimum = levels[environment_level] or levels.info
local scope_levels = {}
local sequence = 0
local console_enabled = true
local file_sink = nil
local file_format = "text"
local file_rotation = nil
local screen_sink = nil

local function screen_text(value, max_bytes)
  if #value <= max_bytes then
    return value
  end
  local finish = max_bytes - 3
  while finish > 0 do
    local byte = value:byte(finish + 1)
    if not byte or byte < 128 or byte > 191 then
      break
    end
    finish = finish - 1
  end
  return value:sub(1, finish) .. "..."
end

local function enabled(level, scope)
  return levels[level] >= (scope_levels[scope] or minimum)
    and (console_enabled or file_sink ~= nil or screen_sink ~= nil)
end

-- JSON strings preserve valid UTF-8, escape controls, and replace invalid
-- bytes. Limits are applied before escaping so work stays bounded.
local function json_string(value, limit, issues)
  if #value > limit then
    value = screen_text(value, limit)
    issues["string limit"] = true
  end
  local invalid = false
  if value:find("[\128-\255]") then
    local chunks, start, index = {}, 1, 1
    while index <= #value do
      local byte = value:byte(index)
      local size = byte < 128 and 1
        or byte >= 194 and byte <= 223 and 2
        or byte >= 224 and byte <= 239 and 3
        or byte >= 240 and byte <= 244 and 4
      local valid = size and index + size - 1 <= #value
      if valid and size > 1 then
        local second = value:byte(index + 1)
        valid = second >= 128
          and second <= 191
          and (byte ~= 224 or second >= 160)
          and (byte ~= 237 or second < 160)
          and (byte ~= 240 or second >= 144)
          and (byte ~= 244 or second < 144)
        for offset = 2, size - 1 do
          local continuation = value:byte(index + offset)
          valid = valid and continuation >= 128 and continuation <= 191
        end
      end
      if valid then
        index = index + size
      else
        chunks[#chunks + 1] = value:sub(start, index - 1)
        chunks[#chunks + 1] = "\239\191\189"
        issues["invalid UTF-8"] = true
        invalid = true
        index = index + 1
        start = index
      end
    end
    chunks[#chunks + 1] = value:sub(start)
    value = table.concat(chunks)
  end
  return '"' .. value:gsub('[%z\1-\31"\\]', function(character)
    if character == '"' or character == "\\" then
      return "\\" .. character
    end
    return string.format("\\u%04x", character:byte())
  end) .. '"',
    not invalid
end

local function encode_fields(fields, issues)
  local seen, count, remaining = {}, 0, 8192
  local function bounded(encoded)
    if #encoded > remaining then
      issues["record size limit"] = true
      return "null"
    end
    remaining = remaining - #encoded
    return encoded
  end
  local function encode(value, depth)
    local kind = type(value)
    if kind == "string" then
      return bounded(json_string(value, 256, issues))
    end
    if kind == "boolean" then
      return bounded(tostring(value))
    end
    if kind == "number" then
      if value ~= value or value == math.huge or value == -math.huge then
        issues["non-finite number"] = true
        return "null"
      end
      return bounded((string.format("%.17g", value):gsub(",", ".")))
    end
    if kind ~= "table" then
      issues["unsupported value"] = true
      return "null"
    end
    if seen[value] then
      issues["cycle"] = true
      return "null"
    end
    if depth > 4 then
      issues["depth limit"] = true
      return "null"
    end
    seen[value] = true
    local keys, scanned, largest, array = {}, 0, 0, depth > 0
    for key in next, value do
      scanned = scanned + 1
      if scanned > 64 then
        issues["field limit"] = true
        array = false
        break
      end
      if type(key) == "number" and key >= 1 and key <= 64 and key % 1 == 0 then
        largest = math.max(largest, key)
        keys[#keys + 1] = key
      elseif type(key) == "string" and #key <= 128 then
        keys[#keys + 1] = key
        array = false
      else
        issues["unsupported key"] = true
        array = false
      end
    end
    array = array and #keys > 0 and largest == #keys
    table.sort(keys, function(left, right)
      if type(left) == type(right) then
        return left < right
      end
      return type(left) < type(right)
    end)
    local entries = {}
    for _, key in ipairs(keys) do
      if count >= 64 or remaining <= 0 then
        issues[count >= 64 and "field limit" or "record size limit"] = true
        break
      end
      if array or type(key) == "string" then
        local label, valid_key = "", true
        if not array then
          label, valid_key = json_string(key, 128, issues)
          label = label .. ":"
        end
        if #label > remaining then
          issues["record size limit"] = true
          break
        end
        if valid_key then
          remaining = remaining - #label
          count = count + 1
          entries[#entries + 1] = label .. encode(rawget(value, key), depth + 1)
        else
          issues["unsupported key"] = true
        end
      else
        issues["unsupported key"] = true
      end
    end
    seen[value] = nil
    return (array and "[" or "{") .. table.concat(entries, ",") .. (array and "]" or "}")
  end
  return encode(fields, 0)
end

local function caller_location(caller)
  local source = caller and caller.source
  if source and source:sub(1, 1) == "@" and caller.currentline > 0 then
    return source:sub(2), caller.currentline
  end
end

local function record_json(level, scope, event, fields, message, source, line)
  sequence = sequence + 1
  local issues = {}
  local parts = {
    '"v":1',
    '"sequence":' .. sequence,
    '"time":' .. os.time() * 1000,
    '"level":' .. json_string(level, 8, issues),
    '"scope":' .. json_string(scope, 128, issues),
  }
  local encoded_fields
  if event then
    parts[#parts + 1] = '"event":' .. json_string(event, 128, issues)
    encoded_fields = encode_fields(fields, issues)
    parts[#parts + 1] = '"fields":' .. encoded_fields
  else
    parts[#parts + 1] = '"message":' .. json_string(message, 1024, issues)
  end
  if source and #source <= 1024 and not source:find("%c") then
    local encoded, valid = json_string(source, 1024, issues)
    if valid then
      parts[#parts + 1] = '"source":' .. encoded
      parts[#parts + 1] = '"line":' .. line
    else
      issues["source omitted"] = true
    end
  elseif source then
    issues["source omitted"] = true
  end
  local notices = {}
  for issue in pairs(issues) do
    notices[#notices + 1] = json_string(issue, 64, {})
  end
  table.sort(notices)
  if #notices > 0 then
    parts[#parts + 1] = '"issues":[' .. table.concat(notices, ",") .. "]"
  end
  return "{" .. table.concat(parts, ",") .. "}", encoded_fields, #notices > 0
end

local function open_buffered_file(path, bytes)
  local file, err = love.filesystem.newFile(path, "a")
  if not file then
    return nil, err
  end
  local buffered, buffer_err = file:setBuffer("full", bytes)
  if not buffered then
    file:close()
    return nil, buffer_err
  end
  return file
end

-- Rotation uses append-only numbered segments. No rename, copy, or truncate
-- runs on the game thread, and the same save-directory APIs own all writes.
local function prepare_rotation(settings, path, bytes)
  local max_bytes = settings.maxBytes
  if max_bytes == nil then
    assert(settings.maxFiles == nil, "Log.configure maxFiles requires maxBytes")
    return nil
  end
  assert(
    type(max_bytes) == "number"
      and max_bytes % 1 == 0
      and max_bytes >= 16384
      and max_bytes <= 1073741824,
    "Log.configure file maxBytes must be an integer from 16384 to 1073741824"
  )
  local max_files = settings.maxFiles == nil and 3 or settings.maxFiles
  assert(
    type(max_files) == "number" and max_files % 1 == 0 and max_files >= 1 and max_files <= 50,
    "Log.configure file maxFiles must be an integer from 1 to 50"
  )
  local directory, name = path:match("^(.*)/([^/]+)$")
  directory, name = directory or "", name or path
  local stem, extension = name:match("^(.+)(%.[^%.]+)$")
  stem, extension = stem or name, extension or ""
  local prefix = stem .. ".tua-"
  local folder = directory == "" and "" or directory .. "/"
  local filesystem = love.filesystem
  local save = filesystem.getSaveDirectory()
  local files, highest = {}, 0
  for _, item in ipairs(filesystem.getDirectoryItems(directory)) do
    local number
    if item == name then
      number = 0
    elseif item:sub(1, #prefix) == prefix and item:sub(#prefix + 9) == extension then
      local digits = item:sub(#prefix + 1, #prefix + 8)
      if digits:match("^%d%d%d%d%d%d%d%d$") then
        number = tonumber(digits)
      end
    end
    if number then
      highest = math.max(highest, number)
      local candidate = folder .. item
      if
        filesystem.getInfo(candidate, "file") and filesystem.getRealDirectory(candidate) == save
      then
        files[#files + 1] = { path = candidate, number = number }
      end
    end
  end
  table.sort(files, function(left, right)
    return left.number < right.number
  end)
  if #files == 0 then
    files[1] = { path = path, number = 0 }
  end
  return {
    files = files,
    highest = highest,
    prefix = folder .. prefix,
    extension = extension,
    maxBytes = max_bytes,
    maxFiles = max_files,
    bufferBytes = bytes,
    size = 0,
  }
end

-- A crash can leave an unterminated record. Keep those bytes intact and
-- separate the next record so it can still be read independently.
local function append_boundary(file, path, size)
  if size == 0 then
    return 0
  end
  local filesystem = love.filesystem
  if filesystem.getRealDirectory(path) ~= filesystem.getSaveDirectory() then
    return nil, "could not inspect the existing save-directory log"
  end
  local reader, err = filesystem.newFile(path, "r")
  if not reader then
    return nil, err
  end
  local last
  if reader:seek(size - 1) then
    last = reader:read(1)
  end
  reader:close()
  if not last or #last ~= 1 then
    return nil, "could not read the last log byte"
  end
  if last == "\n" then
    return size
  end
  local ok, write_err = file:write("\n")
  if not ok then
    return nil, write_err
  end
  return size + 1
end

local function stop_file(message)
  local failed = file_sink
  file_sink, file_rotation = nil, nil
  if failed then
    failed:close()
  end
  print("[error] [Log] file output stopped: " .. tostring(message))
end

local function prune_files(rotation)
  local filesystem = love.filesystem
  while #rotation.files > rotation.maxFiles do
    local oldest = rotation.files[1].path
    -- An absent file was already removed. Never delete a source asset or a
    -- directory, even if it shares a segment name.
    if
      filesystem.getInfo(oldest)
      and filesystem.getRealDirectory(oldest) == filesystem.getSaveDirectory()
    then
      if not filesystem.getInfo(oldest, "file") or not filesystem.remove(oldest) then
        return false, "could not remove old log segment " .. oldest
      end
    end
    table.remove(rotation.files, 1)
  end
  return true
end

local function rotate_file(rotation)
  local flushed, flush_err = file_sink:flush()
  if not flushed then
    return false, flush_err
  end
  if rotation.highest >= 99999999 then
    return false, "log segment number exhausted"
  end
  local number = rotation.highest + 1
  local path = rotation.prefix .. string.format("%08d", number) .. rotation.extension
  if love.filesystem.getInfo(path) then
    return false, "log segment already exists: " .. path
  end
  local next_file, err = open_buffered_file(path, rotation.bufferBytes)
  if not next_file then
    return false, err
  end
  local previous = file_sink
  file_sink = next_file
  previous:close()
  rotation.size = 0
  rotation.highest = number
  rotation.files[#rotation.files + 1] = { path = path, number = number }
  return prune_files(rotation)
end

local function write_file(line, level)
  if not file_sink then
    return
  end
  local rotation = file_rotation
  if rotation then
    if #line + 1 > rotation.maxBytes then
      -- Preserve JSON Lines record boundaries even if a future version
      -- grows beyond the minimum supported segment size.
      if file_format == "jsonl" then
        stop_file("structured record exceeds log segment size")
        return
      end
      line = screen_text(line, rotation.maxBytes - 1)
    end
    if rotation.size > 0 and rotation.size + #line + 1 > rotation.maxBytes then
      local rotated, err = rotate_file(rotation)
      if not rotated then
        stop_file(err)
        return
      end
    end
  end
  local ok, err = file_sink:write(line .. "\n")
  if not ok then
    stop_file(err)
    return
  end
  if rotation then
    rotation.size = rotation.size + #line + 1
  end
  if level == "error" then
    local flushed, flush_err = file_sink:flush()
    if not flushed then
      stop_file(flush_err)
    end
  end
end

local screen_colors = {
  trace = { 0.72, 0.76, 0.80 },
  debug = { 0.55, 0.82, 1 },
  info = { 0.95, 0.96, 0.98 },
  warn = { 1, 0.82, 0.35 },
  error = { 1, 0.56, 0.55 },
}

local function write_screen(level, prefix, text)
  local screen = screen_sink
  if not screen then
    return
  end
  local timestamp = ""
  if screen.timestamps then
    local second = os.time()
    if screen.lastSecond ~= second then
      screen.lastSecond = second
      screen.timestamp = os.date("%H:%M:%S", second) .. " "
    end
    timestamp = screen.timestamp
  end
  local entry = screen.entries[screen.next]
  if not entry then
    entry = {}
    screen.entries[screen.next] = entry
  end
  entry.text = screen_text(timestamp .. prefix .. text, screen.maxBytes)
  entry.level = level
  screen.next = screen.next % screen.lines + 1
  screen.count = math.min(screen.count + 1, screen.lines)
  screen.dirty = true
end

local function emit(level, scope, message, ...)
  -- Keep the frequently filtered text path free of extra calls.
  if levels[level] < (scope_levels[scope] or minimum) then
    return
  end
  if not console_enabled and not file_sink and not screen_sink then
    return
  end
  local text = tostring(message)
  local screen_limit = screen_sink
      and not console_enabled
      and not file_sink
      and screen_sink.maxBytes
    or nil
  if screen_limit then
    text = screen_text(text, screen_limit)
  end
  if select("#", ...) > 0 and (not screen_limit or #text < screen_limit) then
    local values = { text }
    local length = #text
    for index = 1, select("#", ...) do
      local value = tostring(select(index, ...))
      if screen_limit then
        value = screen_text(value, screen_limit)
      end
      values[#values + 1] = value
      length = length + 1 + #value
      if screen_limit and length >= screen_limit then
        break
      end
    end
    text = table.concat(values, "\t")
  end
  local raw_text = text
  text = text:gsub("\r", "\\r"):gsub("\n", "\\n")
  local prefix = "[" .. level .. "] [" .. scope .. "] "
  if console_enabled or file_sink then
    local caller = debug and debug.getinfo and debug.getinfo(3, "Sl")
    local source, source_line = caller_location(caller)
    local line = prefix .. text .. (source and " (" .. source .. ":" .. source_line .. ")" or "")
    if console_enabled then
      print(line)
    end
    if file_sink and file_format == "jsonl" then
      write_file(record_json(level, scope, nil, nil, raw_text, source, source_line), level)
    else
      write_file(line, level)
    end
  end
  write_screen(level, prefix, text)
end

local function emit_event(level, scope, name, fields)
  assert(levels[level], "Log.event needs a valid level")
  if not enabled(level, scope) then
    return
  end
  assert(
    type(name) == "string" and #name > 0 and #name <= 128 and not name:find("%c"),
    "Log.event needs a single-line name of 1 to 128 bytes"
  )
  assert(fields == nil or type(fields) == "table", "Log.event fields must be a table")
  local prefix = "[" .. level .. "] [" .. scope .. "] "
  local text = name
  if console_enabled or file_sink then
    local caller = debug and debug.getinfo and debug.getinfo(3, "Sl")
    local source, source_line = caller_location(caller)
    local record, encoded_fields, incomplete =
      record_json(level, scope, name, fields or {}, nil, source, source_line)
    text = name .. " " .. encoded_fields .. (incomplete and " [fields limited]" or "")
    if console_enabled then
      print("[tua-log:v1] " .. record)
    end
    if file_sink and file_format == "jsonl" then
      write_file(record, level)
    else
      local location = source and " (" .. source .. ":" .. source_line .. ")" or ""
      write_file(prefix .. text .. location, level)
    end
  end
  write_screen(level, prefix, text)
end

local function logger(scope)
  local value = {}
  for level in pairs(levels) do
    value[level] = function(message, ...)
      emit(level, scope, message, ...)
    end
  end
  value.event = function(level, name, fields)
    emit_event(level, scope, name, fields)
  end
  value.isEnabled = function(level)
    assert(levels[level], "Log.isEnabled needs a valid level")
    return enabled(level, scope)
  end
  return value
end

local function validate_scope(name)
  assert(
    type(name) == "string" and name ~= "" and not name:find("]", 1, true) and not name:find("%c"),
    "Log needs a single-line scope name without ]"
  )
end

---@type TuaLogger
local Log = logger("game")
---@param name string
---@return TuaLogScope
function Log.scope(name)
  validate_scope(name)
  return logger(name)
end
---@param level TuaLogLevel
function Log.setLevel(level)
  assert(levels[level], "Log.setLevel needs trace, debug, info, warn, or error")
  minimum = levels[level]
end
---@param name string
---@param level? TuaLogLevel
function Log.setScopeLevel(name, level)
  validate_scope(name)
  assert(level == nil or levels[level], "Log.setScopeLevel needs a valid level or nil")
  scope_levels[name] = levels[level]
end
---@param options TuaLogOptions
function Log.configure(options)
  assert(type(options) == "table", "Log.configure needs an options table")
  local next_screen
  if options.screen then
    local settings = options.screen
    assert(type(settings) == "table", "Log.configure screen needs an options table")
    local lines, max_bytes = settings.lines or 8, settings.maxBytes or 512
    assert(
      type(lines) == "number" and lines % 1 == 0 and lines >= 1 and lines <= 50,
      "Log.configure screen lines must be an integer from 1 to 50"
    )
    assert(
      type(max_bytes) == "number" and max_bytes % 1 == 0 and max_bytes >= 64 and max_bytes <= 2048,
      "Log.configure screen maxBytes must be an integer from 64 to 2048"
    )
    next_screen = {
      entries = {},
      next = 1,
      count = 0,
      lines = lines,
      maxBytes = max_bytes,
      dirty = true,
      colors = settings.colors ~= false,
      timestamps = settings.timestamps ~= false,
    }
  end
  local next_file, next_format, next_rotation = nil, "text", nil
  if options.file then
    local settings = options.file
    assert(
      type(settings) == "table" and type(settings.path) == "string" and settings.path ~= "",
      "Log.configure file needs a relative path"
    )
    next_format = settings.format or "text"
    assert(
      next_format == "text" or next_format == "jsonl",
      "Log.configure file format must be text or jsonl"
    )
    local relative = settings.path:sub(1, 1) ~= "/"
      and not settings.path:find(":", 1, true)
      and not settings.path:find("\\", 1, true)
      and not settings.path:find("%c")
    local parts = {}
    for segment in settings.path:gmatch("[^/]+") do
      if segment == ".." then
        relative = false
      end
      if segment ~= "." then
        parts[#parts + 1] = segment
      end
    end
    assert(
      relative and #parts > 0 and settings.path:sub(-1) ~= "/",
      "Log.configure file path must stay inside the LOVE save directory"
    )
    local file_path = table.concat(parts, "/")
    local bytes = settings.bufferBytes or 8192
    assert(
      type(bytes) == "number" and bytes >= 256 and bytes <= 1048576 and bytes % 1 == 0,
      "Log.configure bufferBytes must be an integer from 256 to 1048576"
    )
    assert(
      love and love.filesystem and love.filesystem.newFile,
      "Log.configure file output requires LOVE filesystem"
    )
    local directory = file_path:match("^(.*)/[^/]+$")
    if directory then
      local made, make_err = love.filesystem.createDirectory(directory)
      assert(made, "Log.configure could not create log directory: " .. tostring(make_err))
    end
    next_rotation = prepare_rotation(settings, file_path, bytes)
    if file_sink then
      local flushed, flush_err = file_sink:flush()
      assert(flushed, "Log.configure could not flush previous log file: " .. tostring(flush_err))
    end
    local active_path = next_rotation and next_rotation.files[#next_rotation.files].path
      or file_path
    local err
    next_file, err = open_buffered_file(active_path, bytes)
    assert(next_file, "Log.configure could not open log file: " .. tostring(err))
    if next_rotation or next_format == "jsonl" then
      local size, size_err = next_file:getSize()
      if type(size) ~= "number" or size < 0 then
        next_file:close()
        error("Log.configure could not determine log file size: " .. tostring(size_err), 2)
      end
      -- A full rotation segment will be replaced before the next record.
      if not next_rotation or size < next_rotation.maxBytes then
        local recovered, recovery_err = append_boundary(next_file, active_path, size)
        if not recovered then
          next_file:close()
          error("Log.configure could not resume log file: " .. tostring(recovery_err), 2)
        end
        size = recovered
      end
      if next_rotation then
        next_rotation.size = size
      end
    end
  end
  local previous = file_sink
  local previous_screen = screen_sink
  file_sink = next_file
  file_format = next_format
  file_rotation = next_rotation
  screen_sink = next_screen
  console_enabled = options.console ~= false
  if previous then
    previous:close()
  end
  if file_rotation then
    local pruned, err = prune_files(file_rotation)
    if not pruned then
      stop_file(err)
    end
  end
  if previous_screen and previous_screen.text and previous_screen.text.release then
    previous_screen.text:release()
  end
end
function Log.flush()
  if not file_sink then
    return
  end
  local ok, err = file_sink:flush()
  assert(ok, "Log.flush failed: " .. tostring(err))
end
function Log.close()
  local previous = file_sink
  file_sink, file_rotation = nil, nil
  if previous then
    previous:close()
  end
end
---@param x? number
---@param y? number
function Log.draw(x, y)
  local screen = screen_sink
  if not screen or screen.count == 0 then
    return
  end
  assert(love and love.graphics and love.graphics.newText, "Log.draw needs LOVE graphics")
  if screen.dirty then
    local visible = {}
    for index = 1, screen.count do
      local slot = (screen.next - screen.count + index - 2) % screen.lines + 1
      local entry = screen.entries[slot]
      if screen.colors then
        visible[#visible + 1] = screen_colors[entry.level]
        visible[#visible + 1] = entry.text .. (index < screen.count and "\n" or "")
      else
        visible[index] = entry.text
      end
    end
    local value = screen.colors and visible or table.concat(visible, "\n")
    if screen.text then
      screen.text:set(value)
    else
      screen.text = love.graphics.newText(love.graphics.getFont(), value)
    end
    screen.width, screen.height = screen.text:getWidth() + 8, screen.text:getHeight() + 8
    screen.dirty = false
  end
  x, y = x or 8, y or 8
  love.graphics.push("all")
  love.graphics.origin()
  love.graphics.setColor(0, 0, 0, 0.75)
  love.graphics.rectangle("fill", x - 4, y - 4, screen.width, screen.height)
  love.graphics.setColor(1, 1, 1, 1)
  love.graphics.draw(screen.text, x, y)
  love.graphics.pop()
end
function Log.clearScreen()
  local screen = screen_sink
  if not screen then
    return
  end
  screen.entries, screen.next, screen.count, screen.dirty = {}, 1, 0, true
end
return Log
