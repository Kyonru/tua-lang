-- Loaded only by Tua's temporary profiling launcher, never by a game build.
local reportPath, stopPath, durationSeconds, options = ...
options = options or {}
local M = {}
local MAX_FRAMES, MAX_STACKS, MAX_SAMPLE_EVENTS = 2048, 512, 4096
local frames, stacks, frameCount, stackCount, sampleCount = {}, {}, 0, 0, 0
local stackOrder, stackIds, sampleEvents, sampleEventCount = {}, {}, {}, 0
local droppedSamples, profile, profileError = 0, nil, nil
local startTime, ended = nil, false
local updateMs, drawMs, presentMs, drawCalls, luaKb = nil, nil, nil, nil, nil
local gcSamples, vmStates = 0, {}
local errorMessage, errorTraceback
local originalUpdate, originalDraw
local restorePresent
local trace, traceError
local input, inputError
local jitEnabledStart

local function clock()
  return love and love.timer and love.timer.getTime and love.timer.getTime() or os.clock()
end

local function finite(value)
  return type(value) == "number" and value == value and value ~= math.huge and value ~= -math.huge
end

local function number(value)
  return finite(value) and string.format("%.6f", value) or "null"
end

local function quote(value)
  return '"' .. tostring(value):gsub('[%z\1-\31\\"]', function(char)
    return string.format("\\u%04x", string.byte(char))
  end) .. '"'
end

local function jitEnabled()
  if not jit or type(jit.status) ~= "function" then return nil end
  local ok, enabled = pcall(jit.status)
  if ok and type(enabled) == "boolean" then return enabled end
end

local function optionalText(value)
  return type(value) == "string" and #value <= 512 and quote(value) or '"unknown"'
end

local function metadataJson()
  local context = options.context or {}
  local loveVersion = "unknown"
  if love and type(love.getVersion) == "function" then
    local ok, major, minor, patch = pcall(love.getVersion)
    if ok then loveVersion = tostring(major) .. "." .. tostring(minor) .. "." .. tostring(patch) end
  end
  local enabled = jitEnabled()
  local benchmark = context.benchmark
  local benchmarkJson = "null"
  if type(benchmark) == "table" then
    benchmarkJson = '{"workload":' .. optionalText(benchmark.workload) ..
      ',"revision":' .. optionalText(benchmark.revision) ..
      ',"warmupUpdates":' .. number(benchmark.warmupUpdates) ..
      ',"repetitions":' .. number(benchmark.repetitions) .. '}'
  end
  return '{"mode":"profiled","loveVersion":' .. quote(loveVersion) ..
    ',"luaVersion":' .. optionalText(_VERSION) ..
    ',"luaJitVersion":' .. optionalText(jit and jit.version) ..
    ',"jitEnabledStart":' .. (jitEnabledStart == nil and "null" or tostring(jitEnabledStart)) ..
    ',"jitEnabledEnd":' .. (enabled == nil and "null" or tostring(enabled)) ..
    ',"target":' .. optionalText(context.target) ..
    ',"buildIdentity":' .. optionalText(context.buildIdentity) ..
    ',"revision":' .. optionalText(context.revision) ..
    ',"gcPolicy":' .. optionalText(context.gcPolicy) ..
    ',"benchmark":' .. benchmarkJson .. '}'
end

local function writeReport(reason)
  if ended then return end
  ended = true
  if profile then pcall(profile.stop) end
  if trace then trace.stop() end
  if input then input.stop() end
  if originalUpdate then love.update = originalUpdate end
  if originalDraw then love.draw = originalDraw end
  if restorePresent then restorePresent() end
  local now = clock()
  local parts = {
    '{"version":1,"reason":', quote(reason),
    ',"metadata":', metadataJson(),
    ',"durationMs":', number(startTime and (now - startTime) * 1000 or 0),
    ',"frameCount":', tostring(frameCount),
    ',"sampleCount":', tostring(sampleCount),
    ',"droppedSamples":', tostring(droppedSamples),
    ',"profileError":', profileError and quote(profileError) or "null",
    ',"errorMessage":', errorMessage and quote(errorMessage) or "null",
    ',"errorTraceback":', errorTraceback and quote(errorTraceback) or "null",
    ',"frames":['
  }
  local retained = math.min(frameCount, MAX_FRAMES)
  for index = frameCount - retained + 1, frameCount do
    local item = frames[(index - 1) % MAX_FRAMES + 1]
    if index > frameCount - retained + 1 then parts[#parts + 1] = "," end
    parts[#parts + 1] = '{"index":' .. index .. ',"wallMs":' .. number(item.wallMs) ..
      ',"updateMs":' .. number(item.updateMs) .. ',"drawMs":' .. number(item.drawMs) ..
      ',"presentMs":' .. number(item.presentMs) ..
      ',"drawCalls":' .. number(item.drawCalls) .. ',"luaKb":' .. number(item.luaKb) ..
      ',"gcSamples":' .. tostring(item.gcSamples) .. '}'
  end
  parts[#parts + 1] = '],"stacks":['
  for index, stack in ipairs(stackOrder) do
    if index > 1 then parts[#parts + 1] = "," end
    local count = stacks[stack]
    parts[#parts + 1] = '{"stack":' .. quote(stack) .. ',"count":' .. tostring(count) .. '}'
  end
  parts[#parts + 1] = '],"sampleEvents":['
  local retainedSamples = math.min(sampleEventCount, MAX_SAMPLE_EVENTS)
  for index = sampleEventCount - retainedSamples + 1, sampleEventCount do
    if index > sampleEventCount - retainedSamples + 1 then parts[#parts + 1] = "," end
    local item = sampleEvents[(index - 1) % MAX_SAMPLE_EVENTS + 1]
    parts[#parts + 1] = '{"stackId":' .. item.stackId .. ',"atMs":' .. number(item.atMs) ..
      ',"count":' .. item.count .. '}'
  end
  parts[#parts + 1] = '],"sampleEventsDropped":' .. tostring(sampleEventCount - retainedSamples)
  parts[#parts + 1] = ',"vmStates":{'
  local first = true
  for state, count in pairs(vmStates) do
    if not first then parts[#parts + 1] = "," end
    first = false
    parts[#parts + 1] = quote(state) .. ":" .. tostring(count)
  end
  parts[#parts + 1] = '},"traceError":' .. (traceError and quote(traceError) or "null")
  local traced, recent, dropped = {}, {}, 0
  if trace then traced, recent, dropped = trace.snapshot() end
  parts[#parts + 1] = ',"droppedTraces":' .. tostring(dropped) .. ',"traces":['
  for index, item in ipairs(traced) do
    if index > 1 then parts[#parts + 1] = "," end
    parts[#parts + 1] = '{"kind":' .. quote(item.kind) .. ',"name":' .. quote(item.name) ..
      ',"location":' .. (item.location and quote(item.location) or "null") ..
      ',"calls":' .. tostring(item.calls) .. ',"totalMs":' .. number(item.totalMs) ..
      ',"worstMs":' .. number(item.worstMs) .. '}'
  end
  parts[#parts + 1] = '],"recentTraces":['
  for index, item in ipairs(recent) do
    if index > 1 then parts[#parts + 1] = "," end
    parts[#parts + 1] = '{"kind":' .. quote(item.kind) .. ',"name":' .. quote(item.name) ..
      ',"location":' .. (item.location and quote(item.location) or "null") ..
      ',"elapsedMs":' .. number(item.elapsedMs) .. '}'
  end
  parts[#parts + 1] = '],"inputError":' .. (inputError and quote(inputError) or "null")
  if input then
    local recorded = input.snapshot()
    parts[#parts + 1] = ',"input":{"seed":' .. tostring(recorded.seed) ..
      ',"dropped":' .. tostring(recorded.dropped) .. ',"events":['
    for index, event in ipairs(recorded.events) do
      if index > 1 then parts[#parts + 1] = "," end
      parts[#parts + 1] = '{"frame":' .. tostring(event.frame) .. ',"name":' .. quote(event.name) .. ',"args":['
      for argument, value in ipairs(event.args) do
        if argument > 1 then parts[#parts + 1] = "," end
        parts[#parts + 1] = type(value) == "string" and quote(value) or tostring(value)
      end
      parts[#parts + 1] = "]}"
    end
    parts[#parts + 1] = "]}"
  else parts[#parts + 1] = ',"input":null' end
  parts[#parts + 1] = "}"
  local temporary = reportPath .. ".tmp"
  local file = io.open(temporary, "wb")
  if not file then return end
  file:write(table.concat(parts))
  file:close()
  os.rename(temporary, reportPath)
end

function M.beforeGame()
  if type(options.trace) == "table" and next(options.trace) ~= nil then
    local ok, result = pcall(function()
      return assert(loadfile(options.tracePath))()(options.trace)
    end)
    if ok then trace = result else traceError = tostring(result) end
  end
  if options.inputSeed then
    local ok, result = pcall(function()
      return assert(loadfile(options.inputPath))().record(options.inputSeed, function() return frameCount end)
    end)
    if ok then input = result else inputError = tostring(result) end
  end
end

function M.gameLoadFailed(message)
  errorMessage = tostring(message)
  errorTraceback = debug and debug.traceback and debug.traceback(errorMessage, 2) or errorMessage
  writeReport("error")
end

local function start()
  startTime = clock()
  jitEnabledStart = jitEnabled()
  local ok, value = pcall(require, "jit.profile")
  if not ok or type(value) ~= "table" or type(value.start) ~= "function" then
    profileError = "LuaJIT statistical profiler is unavailable in this LÖVE runtime"
    return
  end
  profile = value
  local started, reason = pcall(profile.start, "li10", function(thread, count, vmState)
    sampleCount = sampleCount + count
    vmStates[vmState] = (vmStates[vmState] or 0) + count
    if vmState == "G" then gcSamples = gcSamples + count end
    local stack = profile.dumpstack(thread, "pl\n", 8)
    if #stack > 1024 then stack = stack:sub(1, 1024) end
    if stacks[stack] then stacks[stack] = stacks[stack] + count
    elseif stackCount < MAX_STACKS then
      stacks[stack] = count
      stackCount = stackCount + 1
      stackOrder[stackCount] = stack
      stackIds[stack] = stackCount
    else droppedSamples = droppedSamples + count end
    local stackId = stackIds[stack]
    if stackId then
      sampleEventCount = sampleEventCount + 1
      sampleEvents[(sampleEventCount - 1) % MAX_SAMPLE_EVENTS + 1] = {
        stackId = stackId, atMs = (clock() - startTime) * 1000, count = count,
      }
    end
  end)
  if not started then profileError = tostring(reason); profile = nil end
end

function M.install()
  local originalErrorHandler = love.errorhandler
  love.errorhandler = function(message)
    errorMessage = tostring(message)
    errorTraceback = debug and debug.traceback and debug.traceback(errorMessage, 2) or errorMessage
    writeReport("error")
    if originalErrorHandler then return originalErrorHandler(message) end
  end
  local originalRun = love.run
  if type(originalRun) ~= "function" then
    profileError = "LÖVE did not provide love.run"
    writeReport("unavailable")
    return
  end
  love.run = function(...)
    local frame = originalRun(...)
    if type(frame) ~= "function" then
      profileError = "love.run did not return a frame function"
      writeReport("unavailable")
      return frame
    end
    originalUpdate, originalDraw = love.update, love.draw
    if type(originalUpdate) == "function" then
      love.update = function(...)
        local before = clock()
        local result = originalUpdate(...)
        updateMs = (clock() - before) * 1000
        return result
      end
    end
    if type(originalDraw) == "function" then
      love.draw = function(...)
        local before = clock()
        local result = originalDraw(...)
        drawMs = (clock() - before) * 1000
        if love.graphics and love.graphics.getStats then
          local ok, stats = pcall(love.graphics.getStats)
          if ok and type(stats) == "table" then drawCalls = stats.drawcalls end
        end
        return result
      end
    end
    local graphics = love.graphics
    local present = graphics and graphics.present
    if type(present) == "function" then
      local function recordPresent(before, ...)
        presentMs = (presentMs or 0) + (clock() - before) * 1000
        return ...
      end
      local function timedPresent(...)
        return recordPresent(clock(), present(...))
      end
      graphics.present = timedPresent
      restorePresent = function()
        if graphics.present == timedPresent then graphics.present = present end
      end
    end
    start()
    local nextStopCheck = 0
    return function(...)
      if ended then return frame(...) end
      local before = clock()
      local result = frame(...)
      frameCount = frameCount + 1
      if frameCount % 10 == 1 then luaKb = collectgarbage("count") end
      frames[(frameCount - 1) % MAX_FRAMES + 1] = {
        wallMs = (clock() - before) * 1000, updateMs = updateMs,
        drawMs = drawMs, presentMs = presentMs, drawCalls = drawCalls, luaKb = luaKb, gcSamples = gcSamples,
      }
      updateMs, drawMs, presentMs, drawCalls, gcSamples = nil, nil, nil, nil, 0
      local now = clock()
      if not ended and durationSeconds > 0 and now - startTime >= durationSeconds then
        writeReport("duration")
      elseif not ended and now >= nextStopCheck then
        nextStopCheck = now + 0.1
        local file = io.open(stopPath, "rb")
        if file then file:close(); writeReport("manual") end
      end
      if result then writeReport("game-ended") end
      return result
    end
  end
end

return M
