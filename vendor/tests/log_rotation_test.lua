local Log = require("tualog")
local old_love, old_print = love, print
local files, warnings = {}, {}
local remove_failure = false
_G.print = function(line)
  warnings[#warnings + 1] = line
end
local filesystem = {}
_G.love = { filesystem = filesystem }
function filesystem.createDirectory()
  return true
end
function filesystem.getSaveDirectory()
  return "/save"
end
function filesystem.getRealDirectory(path)
  return files[path] and files[path].root
end
function filesystem.getInfo(path, kind)
  if files[path] and (not kind or kind == "file") then
    return { type = "file", size = #files[path].data }
  end
end
function filesystem.getDirectoryItems(directory)
  local found = {}
  local prefix = directory == "" and "" or directory .. "/"
  for path in pairs(files) do
    if path:sub(1, #prefix) == prefix then
      found[#found + 1] = path:sub(#prefix + 1)
    end
  end
  return found
end
function filesystem.remove(path)
  if remove_failure then
    return false
  end
  assert(files[path].root == "/save", "remove must remain in the save directory")
  files[path] = nil
  return true
end
function filesystem.newFile(path, mode)
  if mode == "r" then
    local cursor = 0
    local record = files[path]
    if not record then
      return nil, "not found"
    end
    return {
      seek = function(_, offset)
        cursor = offset
        return true
      end,
      read = function(_, size)
        return record.data:sub(cursor + 1, cursor + size)
      end,
      close = function()
        return true
      end,
    }
  end
  assert(mode == "a", "rotation must only write in append mode")
  if not files[path] then
    files[path] = { data = "", root = "/save" }
  end
  local record = files[path]
  local file = {}
  function file:setBuffer()
    return true
  end
  function file:write(line)
    assert(not self.closed)
    record.data = record.data .. line
    return true
  end
  function file:flush()
    return true
  end
  function file:close()
    self.closed = true
    return true
  end
  function file:getSize()
    return #record.data
  end
  return file
end
local function count_saved()
  local count = 0
  for _, file in pairs(files) do
    if file.root == "/save" then
      count = count + 1
    end
  end
  return count
end
local ok, err = pcall(function()
  files["logs/game.tua-00000003.log"] = { data = "packaged asset", root = "/source" }
  local settings = { path = "logs/game.log", maxBytes = 16384, maxFiles = 2 }
  Log.configure({ console = false, file = settings })
  for index = 1, 6 do
    Log.info("record " .. index, string.rep("x", 9000))
  end
  assert(count_saved() == 2, "retention includes the current file")
  assert(files["logs/game.tua-00000003.log"].data == "packaged asset")
  assert(files["logs/game.tua-00000007.log"].data:find("record 5", 1, true))
  assert(files["logs/game.tua-00000008.log"].data:find("record 6", 1, true))
  for _, file in pairs(files) do
    if file.root == "/save" then
      assert(#file.data <= settings.maxBytes)
    end
  end

  Log.close()
  files["logs/game.tua-00000008.log"].data = files["logs/game.tua-00000008.log"].data
    .. "incomplete"
  Log.configure({ console = false, file = settings })
  Log.info("resumed")
  assert(files["logs/game.tua-00000008.log"].data:find("incomplete\n[info]", 1, true))
  assert(files["logs/game.tua-00000008.log"].data:find("resumed", 1, true))
  Log.info(string.rep("é", 20000))
  assert(#files["logs/game.tua-00000009.log"].data <= settings.maxBytes)
  assert(count_saved() == 2)
  assert(not pcall(Log.configure, { file = { path = "logs/game.log", maxFiles = 2 } }))
  assert(not pcall(Log.configure, { file = { path = "../escape", maxBytes = 16384 } }))
  assert(Log.isEnabled("info"))

  remove_failure = true
  Log.info(string.rep("x", 12000))
  assert(not Log.isEnabled("info"), "rotation stops after a retention failure")
  assert(warnings[#warnings]:find("could not remove old log segment", 1, true))
  assert(count_saved() == 3, "failed retention does not continue growing")
  Log.info("ignored")
  assert(count_saved() == 3)

  remove_failure = false
  Log.configure({
    console = false,
    file = {
      path = "logs/events.jsonl",
      format = "jsonl",
      maxBytes = 16384,
      maxFiles = 2,
    },
  })
  local fields = {}
  for index = 1, 24 do
    fields["field" .. index] = string.rep("x", 256)
  end
  for _ = 1, 9 do
    Log.event("info", "rotation.event", fields)
  end
  Log.close()
  local segments = 0
  for path, file in pairs(files) do
    if path:find("logs/events", 1, true) then
      segments = segments + 1
      assert(#file.data <= 16384)
      assert(file.data:sub(-1) == "\n")
      for line in file.data:gmatch("[^\n]+") do
        assert(line:match('^{"v":1,') and line:sub(-1) == "}")
      end
    end
  end
  assert(segments == 2, "JSON Lines rotation retains complete records and bounded files")
end)
Log.configure({ console = true })
_G.love, _G.print = old_love, old_print
assert(ok, tostring(err))
