-- Tua's optional, Lua 5.1-compatible game logger. The editor recognizes the
-- level and scope tags and maps the generated Lua call site back to Tua.

---@alias TuaLogLevel "trace"|"debug"|"info"|"warn"|"error"

---@class TuaLogFileOptions
---@field path string Relative path inside the LOVE save directory.
---@field bufferBytes? number Full-buffer size in bytes; 8192 by default.
---@field format? "text"|"jsonl" File format; text by default.

---@class TuaLogScreenOptions
---@field lines? number Maximum visible messages from 1 to 50; 8 by default.
---@field maxBytes? number Maximum UTF-8 bytes per message from 64 to 2048; 512 by default.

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
local minimum = levels.info
local scope_levels = {}
local sequence = 0
local console_enabled = true
local file_sink = nil
local file_format = "text"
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

local function write_file(line, level)
  if not file_sink then
    return
  end
  local ok, err = file_sink:write(line .. "\n")
  if not ok then
    local failed = file_sink
    file_sink = nil
    failed:close()
    print("[error] [Log] file output stopped: " .. tostring(err))
  elseif level == "error" then
    local flushed, flush_err = file_sink:flush()
    if not flushed then
      print("[error] [Log] file flush failed: " .. tostring(flush_err))
    end
  end
end

local function write_screen(prefix, text)
  local screen = screen_sink
  if not screen then
    return
  end
  screen.entries[screen.next] = screen_text(prefix .. text, screen.maxBytes)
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
  write_screen(prefix, text)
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
  write_screen(prefix, text)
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
    next_screen =
      { entries = {}, next = 1, count = 0, lines = lines, maxBytes = max_bytes, dirty = true }
  end
  local next_file, next_format = nil, "text"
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
      and not settings.path:match("^%a:")
      and not settings.path:find("\\", 1, true)
    for segment in settings.path:gmatch("[^/]+") do
      if segment == ".." then
        relative = false
      end
    end
    assert(relative, "Log.configure file path must stay inside the LOVE save directory")
    local bytes = settings.bufferBytes or 8192
    assert(
      type(bytes) == "number" and bytes >= 256 and bytes <= 1048576 and bytes % 1 == 0,
      "Log.configure bufferBytes must be an integer from 256 to 1048576"
    )
    assert(
      love and love.filesystem and love.filesystem.newFile,
      "Log.configure file output requires LOVE filesystem"
    )
    local directory = settings.path:match("^(.*)/[^/]+$")
    if directory then
      local made, make_err = love.filesystem.createDirectory(directory)
      assert(made, "Log.configure could not create log directory: " .. tostring(make_err))
    end
    local err
    next_file, err = love.filesystem.newFile(settings.path, "a")
    assert(next_file, "Log.configure could not open log file: " .. tostring(err))
    local buffered, buffer_err = next_file:setBuffer("full", bytes)
    if not buffered then
      next_file:close()
      error("Log.configure could not buffer log file: " .. tostring(buffer_err), 2)
    end
  end
  local previous = file_sink
  local previous_screen = screen_sink
  file_sink = next_file
  file_format = next_format
  screen_sink = next_screen
  console_enabled = options.console ~= false
  if previous then
    previous:close()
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
  file_sink = nil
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
      visible[index] = screen.entries[slot]
    end
    local value = table.concat(visible, "\n")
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
