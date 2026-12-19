-- Trusted editor-only driver. Runtime modules and all dialogue records are
-- supplied by the compiler; the loader has no filesystem or project Lua.
local Dialogue = require("tuadialogue")
local Shape = require("tuasave_shape")

local function copy(value)
  if type(value) ~= "table" then return value end
  local result = {}
  for key, item in pairs(value) do result[key] = copy(item) end
  return result
end

local function shape(defaults)
  return Shape.register({}, copy(defaults), copy)
end

for name, cast in pairs(plan.characters) do loaded[name] = cast end

local events, actions, context
if plan.eventModule then
  local schemas = {}
  for _, name in ipairs(plan.events) do schemas[name] = shape({}) end
  events = Dialogue.events(schemas)
  loaded[plan.eventModule] = events
end
if plan.actionModule then
  local schemas = {}
  for _, name in ipairs(plan.actions) do
    -- Every simulated action is presentation-only. Real effects are never run.
    schemas[name] = { payload = shape({}), effect = "presentation" }
  end
  actions = Dialogue.actions(schemas)
  loaded[plan.actionModule] = actions
end
if plan.contextModule then
  context = Dialogue.context({
    facts = shape(input.context or {}),
    locals = shape(input.locals or {}),
    events = events,
    actions = actions,
  })
  loaded[plan.contextModule] = context
end

-- Load source-owned, static localization values into the actual I18n adapter.
-- Dynamic catalog expressions and game configuration code are never invoked.
local smiti = require("smiti18n.init")
for locale, entries in pairs(plan.catalog.entries) do
  for key, value in pairs(entries) do smiti.set(locale .. "." .. key, value) end
end
loaded.tuai18n_config = {
  catalogs = {},
  default_locale = plan.catalog.defaultLocale,
  fallback_locale = plan.catalog.fallbackLocale,
}
local I18n = require("tuai18n")

local source = require(plan.rootModule)
local simulatedOutcome, pending
local handlers = {}
local actionLog = {}
local eventLog = {}
local eventCount = 0
local sequence = 0
local function append(list, value)
  if #list == 128 then table.remove(list, 1) end
  list[#list + 1] = value
end
for _, name in ipairs(plan.actions) do
  handlers[name] = function(payload, request)
    sequence = sequence + 1
    append(actionLog, {
      sequence = sequence,
      name = request.name,
      actionId = request.actionId,
      documentId = request.documentId,
      nodeId = request.nodeId,
      payload = payload,
      outcome = simulatedOutcome,
    })
    if simulatedOutcome == "pending" then
      pending = Dialogue.actionHandle()
      return pending
    end
    return simulatedOutcome == "success"
  end
end

local options = {
  locale = input.locale,
  args = input.args or {},
  history = { capacity = 128, maxBytes = 65536 },
  transitionBudget = 256,
}
if plan.catalog.enabled then
  options.resolve = I18n.dialogue
  options.resolveTemplate = I18n.dialogueTemplate
end
if actions then options.handlers = handlers end
local player
if context then
  player = context.new(source, input.context or {}, options)
elseif actions then
  player = actions.new(source, options)
elseif events then
  player = events.new(source, options)
else
  player = Dialogue.new(source, options)
end
player:start(input.entry)

local function tick(seconds, revealed)
  for _, event in ipairs(player:update(seconds, revealed)) do
    eventCount = eventCount + 1
    sequence = sequence + 1
    event.sequence = sequence
    append(eventLog, event)
  end
end

local accepted = true
for _, step in ipairs(input.steps) do
  if step.kind == "advance" then
    accepted = player:advance()
  elseif step.kind == "choose" then
    accepted = player:choose(step.id)
  elseif step.kind == "tick" then
    tick(step.seconds, step.revealed)
    accepted = true
  elseif step.kind == "action" then
    assert(player:snapshot().state == "awaiting_action", "No action is awaiting a simulated outcome")
    simulatedOutcome = step.outcome
    if pending then
      assert(step.outcome ~= "pending", "A mock action is already pending")
      if step.outcome == "reject" then
        pending:reject("Simulated host rejection")
      elseif step.outcome == "cancel" then
        pending:cancel()
      else
        pending:resolve(step.outcome == "success")
      end
      pending = nil
      sequence = sequence + 1
      append(actionLog, { sequence = sequence, outcome = step.outcome, settlement = true })
    else
      assert(step.outcome ~= "reject" and step.outcome ~= "cancel", "Start a pending action first")
    end
    accepted = player:runAction()
  elseif step.kind == "locale" then
    player:setLocale(step.locale)
    accepted = true
  elseif step.kind == "context" then
    player:updateContext(step.value)
    accepted = true
  elseif step.kind == "locals" then
    player:setLocals(step.value)
    accepted = true
  elseif step.kind == "suspend" then
    accepted = player:suspend()
  elseif step.kind == "resume" then
    accepted = player:resume()
  elseif step.kind == "cancel" then
    accepted = player:cancel()
    pending = nil
  end
end

local snapshot = player:snapshot()
local result = {
  snapshot = snapshot,
  actionPayload = snapshot.action and copy(player.document.nodes[player.current].payload),
  accepted = accepted,
  transcript = player:history(),
  events = eventLog,
  eventCount = eventCount,
  actions = actionLog,
  context = context and player:getContext() or {},
  locals = context and player:getLocals() or {},
}
player:dispose()
return result
