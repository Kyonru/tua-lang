---Independent screen stacks with explicit lifecycle and visit-owned cleanup.
local Scope = require("tuascope")
local Screens = {}
local Stack = {}
Stack.__index = Stack
local Visit = {}
Visit.__index = Visit

local function attempt(errors, callback, ...)
  if not callback then
    return true
  end
  local ok, message = pcall(callback, ...)
  if not ok then
    errors[#errors + 1] = tostring(message)
  end
  return ok
end

local function report(errors)
  if #errors > 0 then
    error(table.concat(errors, "\n"), 0)
  end
end

-- The stack only touches players supplied by the game. A screen without
-- controls does not require Baton or install any LÖVE callbacks.
local function checkPlayer(stack, player)
  assert(
    type(player) == "table" and type(player._screenInput) == "function",
    "screen controls must be an input player or a list of input players"
  )
  assert(
    not player._screenOwner or player._screenOwner == stack,
    "input already belongs to another stack"
  )
  assert(
    player._screenOwner or not player._attached,
    "use a separate player for global and screen controls"
  )
end

-- Sample incoming players before committing the visit. A failed device
-- read must leave the old visit playable and must not install callbacks.
local function preparePlayer(stack, player)
  checkPlayer(stack, player)
  stack.prepared = stack.prepared or {}
  if not stack.prepared[player] then
    stack.prepared[player] = player:_prepareScreenInput()
  end
end

local function prepareControls(stack, controls)
  if controls == nil then
    return
  end
  if type(controls) ~= "table" or controls.update then
    preparePlayer(stack, controls)
    return
  end
  local count = 0
  for index, player in pairs(controls) do
    assert(
      type(index) == "number" and index >= 1 and index % 1 == 0,
      "expected a list of input players"
    )
    preparePlayer(stack, player)
    count = count + 1
    assert(controls[count] ~= nil, "expected a dense list of input players")
  end
end

-- A player shared by two screens in one stack is polled only once.
local function includePlayer(stack, player, enabled)
  local inputs = stack.inputs
  local state = inputs[player]
  if not state then
    checkPlayer(stack, player)
    player._screenOwner = stack
    state = { active = false }
    inputs[player] = state
  end
  state.present = stack.inputFrame
  if enabled then
    state.enabled = stack.inputFrame
  end
end

local function syncInputs(stack, poll)
  stack.inputFrame = stack.inputFrame + 1
  local enabled = true
  for index = #stack.visits, 1, -1 do
    local screen = stack.visits[index].screen
    local controls = screen.controls
    if controls then
      if controls.update then
        includePlayer(stack, controls, enabled)
      else
        for _, player in ipairs(controls) do
          includePlayer(stack, player, enabled)
        end
      end
    end
    enabled = enabled and screen.inputBelow == true
  end
  for player, state in pairs(stack.inputs) do
    if state.enabled ~= stack.inputFrame then
      if state.active then
        player:detach()
        player:_screenInput(false)
        state.active = false
      end
      if state.present ~= stack.inputFrame then
        player._screenOwner = nil
        stack.inputs[player] = nil
      end
    end
  end

  -- Release outgoing players first, even if a resumed device fails to poll.
  for player, state in pairs(stack.inputs) do
    if state.enabled == stack.inputFrame then
      local sample = stack.prepared and stack.prepared[player]
      if sample or not state.active or (poll and stack.skipUpdate) then
        player:_screenInput(true, sample)
        if not state.active then
          player:attach()
          state.active = true
        end
      elseif poll then
        player:update()
      end
    end
  end
end

-- Each visit owns a scope that only its stack closes. A screen can add to it
-- and make child scopes for code that takes a Scope, but cannot end it early.
function Visit:defer(cleanup)
  assert(not self.scope:isClosed(), "screen visit is closed")
  self.scope:defer(cleanup)
end

function Visit:child()
  assert(not self.scope:isClosed(), "screen visit is closed")
  return self.scope:child()
end

function Visit:isClosed()
  return self.scope:isClosed()
end

local function closeVisit(visit, errors)
  local scope = visit.scope
  attempt(errors, scope.close, scope)
  visit.screen = nil
end

-- Hold a screen only while it has a destroy hook left to run. Any other screen
-- can be collected, so a game may build a fresh one for every visit. Checking
-- again on leave finds a hook that a reload added during the visit.
local function retain(stack, screen)
  if screen.destroy and stack.initialized[screen] ~= "retained" then
    stack.initialized[screen] = "retained"
    stack.initializationOrder[#stack.initializationOrder + 1] = screen
  end
end

local function leave(stack, visit, errors)
  retain(stack, visit.screen)
  attempt(errors, visit.screen.leave, visit)
  closeVisit(visit, errors)
end

local function leaveAll(stack, errors)
  local visits = stack.visits
  for index = #visits, 1, -1 do
    local visit = visits[index]
    visits[index] = nil
    leave(stack, visit, errors)
  end
end

local function prepare(stack, screen, errors, ...)
  if not stack.initialized[screen] then
    if not attempt(errors, screen.init) then
      attempt(errors, screen.destroy)
      return nil
    end
    stack.initialized[screen] = "initialized"
  end
  retain(stack, screen)
  local visit = setmetatable({ screen = screen, scope = Scope.new() }, Visit)
  if
    not attempt(errors, screen.enter, visit, ...)
    or not attempt(errors, prepareControls, stack, screen.controls)
  then
    closeVisit(visit, errors)
    return nil
  end
  return visit
end

local function isOpen(stack, screen)
  assert(type(screen) == "table", "expected a screen table")
  for _, visit in ipairs(stack.visits) do
    if visit.screen == screen then
      return true
    end
  end
  return false
end

local function validateDestination(stack, screen)
  assert(not isOpen(stack, screen), "screen is already in this stack; pop back to it or use reset")
end

-- The input that caused a change must not act again in the next screen. Skip the
-- rest of this frame's update, and the text typed by the same key press.
local function changed(stack)
  stack.revision = stack.revision + 1
  stack.skipUpdate = true
  stack.skipText = true
end

local function change(stack, operation, ...)
  assert(not stack.closed, "screen stack is closed")
  assert(not stack.changing, "cannot change screens inside a lifecycle hook")
  stack.changing = true
  local revision = stack.revision
  local ok, message = pcall(operation, stack, ...)
  -- A failed leave can still commit a transition. Always reconcile the
  -- resulting stack, while a failed entry preserves the previous players.
  if stack.revision ~= revision then
    local synced, failure = pcall(syncInputs, stack, false)
    if not synced then
      message = ok and failure or tostring(message) .. "\n" .. tostring(failure)
      ok = false
    end
  end
  stack.prepared = nil
  stack.changing = false
  if not ok then
    error(message, 0)
  end
end

local function switch(stack, screen, ...)
  local errors = {}
  local current = stack.visits[#stack.visits]
  local restart = current and current.screen == screen
  if not restart then
    validateDestination(stack, screen)
  end
  if current and (restart or current.screen.leaveFirst) then
    -- Leave first: a restart never overlaps two visits of one screen, and a
    -- screen marked leaveFirst releases what it holds before the next enters.
    stack.visits[#stack.visits] = nil
    changed(stack)
    leave(stack, current, errors)
    local visit = prepare(stack, screen, errors, ...)
    if visit then
      stack.visits[#stack.visits + 1] = visit
    else
      local previous = stack.visits[#stack.visits]
      if previous then
        attempt(errors, previous.screen.resume, previous)
      end
    end
    report(errors)
    return
  end
  -- Prepare while the current visit is still live so a failed enter can recover.
  local visit = prepare(stack, screen, errors, ...)
  if visit then
    if current then
      leave(stack, current, errors)
    end
    stack.visits[math.max(1, #stack.visits)] = visit
    changed(stack)
  end
  report(errors)
end

local function leavesFirst(stack)
  for _, visit in ipairs(stack.visits) do
    if visit.screen.leaveFirst then
      return true
    end
  end
  return false
end

local function reset(stack, screen, ...)
  local errors = {}
  if isOpen(stack, screen) or leavesFirst(stack) then
    -- Leave first, so two visits of the same instance never overlap, and
    -- screens marked leaveFirst release what they hold before the next enters.
    leaveAll(stack, errors)
    changed(stack)
    stack.visits[1] = prepare(stack, screen, errors, ...)
  else
    local visit = prepare(stack, screen, errors, ...)
    if visit then
      leaveAll(stack, errors)
      stack.visits[1] = visit
      changed(stack)
    end
  end
  report(errors)
end

local function push(stack, screen, ...)
  validateDestination(stack, screen)
  local errors = {}
  local current = stack.visits[#stack.visits]
  if current and not attempt(errors, current.screen.pause, current) then
    attempt(errors, current.screen.resume, current)
    report(errors)
  end
  local visit = prepare(stack, screen, errors, ...)
  if visit then
    stack.visits[#stack.visits + 1] = visit
    changed(stack)
  elseif current then
    attempt(errors, current.screen.resume, current)
  end
  report(errors)
end

local function pop(stack)
  local visits = stack.visits
  local current = visits[#visits]
  if not current then
    return
  end
  local errors = {}
  visits[#visits] = nil
  changed(stack)
  leave(stack, current, errors)
  local previous = visits[#visits]
  if previous then
    attempt(errors, previous.screen.resume, previous)
  end
  report(errors)
end

local function destroy(stack, screen)
  assert(not isOpen(stack, screen), "cannot destroy a screen that is still open")
  if not stack.initialized[screen] then
    return
  end
  stack.initialized[screen] = nil
  for index, initialized in ipairs(stack.initializationOrder) do
    if initialized == screen then
      table.remove(stack.initializationOrder, index)
      break
    end
  end
  if screen.destroy then
    screen.destroy()
  end
end

local function close(stack)
  stack.closed = true
  changed(stack)
  local errors = {}
  leaveAll(stack, errors)
  for index = #stack.initializationOrder, 1, -1 do
    local screen = stack.initializationOrder[index]
    stack.initializationOrder[index] = nil
    stack.initialized[screen] = nil
    attempt(errors, screen.destroy)
  end
  report(errors)
end

function Stack:switch(screen, ...)
  change(self, switch, screen, ...)
end

function Stack:reset(screen, ...)
  change(self, reset, screen, ...)
end

function Stack:push(screen, ...)
  change(self, push, screen, ...)
end

function Stack:pop()
  change(self, pop)
end

function Stack:destroy(screen)
  change(self, destroy, screen)
end

function Stack:close()
  if self.closed then
    return
  end
  change(self, close)
end

function Stack:current()
  local visit = self.visits[#self.visits]
  return visit and visit.screen
end

function Stack:depth()
  return #self.visits
end

local function visibleStart(visits, policy)
  local first = #visits
  while first > 1 and visits[first].screen[policy] do
    first = first - 1
  end
  return math.max(1, first)
end

local function dispatch(stack, hook, policy, ...)
  assert(not stack.changing, "cannot dispatch inside a lifecycle hook")
  local visits = stack.visits
  local revision = stack.revision
  for index = visibleStart(visits, policy), #visits do
    local callback = visits[index].screen[hook]
    if callback then
      callback(...)
    end
    if stack.revision ~= revision then
      break
    end
  end
end

function Stack:update(dt)
  assert(not self.changing, "cannot dispatch inside a lifecycle hook")
  syncInputs(self, true)
  if not self.skipUpdate then
    dispatch(self, "update", "updateBelow", dt)
  end
  -- A change made by the update itself has already stopped it.
  self.skipUpdate = false
  self.skipText = false
end

function Stack:draw()
  dispatch(self, "draw", "drawBelow")
end

-- Look up functions on the original screen table on every dispatch. A reload
-- may replace a function while preserving that table and its visit.
local function event(stack, name, ...)
  assert(not stack.changing, "cannot dispatch inside a lifecycle hook")
  local revision = stack.revision
  for index = #stack.visits, 1, -1 do
    local screen = stack.visits[index].screen
    local callback = screen[name]
    if callback then
      callback(...)
    end
    if stack.revision ~= revision or not screen.inputBelow then
      break
    end
  end
end

for _, name in ipairs({
  "keyreleased",
  "mousepressed",
  "mousereleased",
  "mousemoved",
  "wheelmoved",
  "focus",
}) do
  Stack[name] = function(self, ...)
    event(self, name, ...)
  end
end

function Stack:keypressed(...)
  self.skipText = false
  event(self, "keypressed", ...)
end

function Stack:textinput(...)
  if not self.skipText then
    event(self, "textinput", ...)
  end
end

-- Every open screen shares the window, so covered screens hear about its size
-- too. Copy the visits first: a callback that changes screens must not hide the
-- resize from the ones that stay open.
function Stack:resize(...)
  assert(not self.changing, "cannot dispatch inside a lifecycle hook")
  local open = {}
  for index, visit in ipairs(self.visits) do
    open[index] = visit
  end
  for _, visit in ipairs(open) do
    local callback = not visit.scope:isClosed() and visit.screen.resize
    if callback then
      callback(...)
    end
  end
end

function Screens.new()
  return setmetatable({
    visits = {},
    inputs = {},
    inputFrame = 0,
    initialized = setmetatable({}, { __mode = "k" }),
    initializationOrder = {},
    revision = 0,
    skipUpdate = false,
    skipText = false,
    changing = false,
    closed = false,
  }, Stack)
end

return Screens
