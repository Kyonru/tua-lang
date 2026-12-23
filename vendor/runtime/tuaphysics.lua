-- Typed ownership and contact delivery around stock LÖVE physics.
local Physics = {}
local Integration = {}
Integration.__index = Integration

local function finite(value)
  return type(value) == "number" and value == value and math.abs(value) < math.huge
end

local function unlocked(self)
  assert(not self.closed, "physics world is closed")
  assert(not self.native:isLocked(), "physics world is locked; use physics:defer")
end

local function clearArray(array, first)
  for i = #array, first or 1, -1 do
    array[i] = nil
  end
end

local function maskFor(layers, allowed)
  if allowed == nil then
    return 65535
  end
  local mask, seen = 0, {}
  for _, layer in ipairs(allowed) do
    local bit = layers[layer]
    assert(bit, "unknown physics layer: " .. tostring(layer))
    if not seen[layer] then
      mask = mask + bit
      seen[layer] = true
    end
  end
  return mask
end

local function capture(self, kind, fixtureA, fixtureB)
  local pending = self.pending
  if not pending then
    return
  end
  local a, b = self.fixtures[fixtureA], self.fixtures[fixtureB]
  if a and b then
    self.eventCount = self.eventCount + 1
    local event = pending[self.eventCount] or {}
    event.a, event.b, event.kind = a, b, kind
    event.sensor = a.fixture:isSensor() or b.fixture:isSensor()
    pending[self.eventCount] = event
  end
end

function Physics.new(options)
  assert(
    type(options) == "table" and type(options.layers) == "table",
    "physics needs a layers array"
  )
  local layers, count = {}, 0
  for _, layer in ipairs(options.layers) do
    assert(
      type(layer) == "string" and layer ~= "" and not layers[layer],
      "physics layers must be unique names"
    )
    count = count + 1
    assert(count <= 16, "native physics supports at most 16 collision layers")
    layers[layer] = 2 ^ (count - 1)
  end
  assert(count > 0, "physics needs at least one layer")
  local gx, gy = options.gravityX or 0, options.gravityY or 0
  assert(finite(gx) and finite(gy), "physics gravity must be finite")
  assert(options.sleep == nil or type(options.sleep) == "boolean", "sleep must be a boolean")
  assert(
    not options.onContact or type(options.onContact) == "function",
    "onContact must be a function"
  )
  assert(
    not options.preSolve or type(options.preSolve) == "function",
    "preSolve must be a function"
  )
  local native = love.physics.newWorld(gx, gy, options.sleep ~= false)
  local self = setmetatable({
    native = native,
    layers = layers,
    fixtures = {},
    deferred = {},
    onContact = options.onContact,
    preSolve = options.preSolve,
    nextId = 0,
    count = 0,
    stepping = false,
    closed = false,
  }, Integration)
  native:setCallbacks(function(a, b)
    capture(self, "enter", a, b)
  end, function(a, b)
    capture(self, "exit", a, b)
  end, options.preSolve and function(fixtureA, fixtureB, contact)
    local a, b = self.fixtures[fixtureA], self.fixtures[fixtureB]
    if a and b and not self.callbackFailed then
      -- Do not unwind through a locked Box2D world. Report Lua failures
      -- after the step and let deferred cleanup run with the lock released.
      local ok, problem = pcall(self.preSolve, a, b, contact)
      if not ok then
        self.callbackError = problem
        self.callbackFailed = true
      end
    end
  end or nil)
  return self
end

function Integration:register(fixture, spec)
  unlocked(self)
  assert(
    not fixture:isDestroyed() and fixture:getBody():getWorld() == self.native,
    "fixture belongs to another or destroyed physics world"
  )
  assert(not self.fixtures[fixture], "physics fixture is already registered")
  local category = self.layers[spec.layer]
  assert(category, "unknown physics layer: " .. tostring(spec.layer))
  assert(spec.owner ~= nil, "physics owner is required")
  assert(spec.sensor == nil or type(spec.sensor) == "boolean", "sensor must be a boolean")
  local mask = maskFor(self.layers, spec.collidesWith)
  local _, _, group = fixture:getFilterData()
  fixture:setFilterData(category, mask, group)
  if spec.sensor ~= nil then
    fixture:setSensor(spec.sensor)
  end
  self.nextId = self.nextId + 1
  local collider = { id = self.nextId, fixture = fixture, layer = spec.layer, owner = spec.owner }
  self.fixtures[fixture] = collider
  self.count = self.count + 1
  return collider
end

local function forget(self, fixture)
  if self.fixtures[fixture] then
    self.fixtures[fixture] = nil
    self.count = self.count - 1
  end
end

function Integration:contains(collider)
  return self.fixtures[collider.fixture] == collider and not collider.fixture:isDestroyed()
end

function Integration:remove(collider)
  unlocked(self)
  local fixture = collider.fixture
  if self.fixtures[fixture] ~= collider then
    return false
  end
  forget(self, fixture)
  if not fixture:isDestroyed() then
    fixture:destroy()
  end
  return true
end

function Integration:destroyBody(body)
  unlocked(self)
  if body:isDestroyed() then
    return false
  end
  assert(body:getWorld() == self.native, "body belongs to another physics world")
  for _, fixture in ipairs(body:getFixtures()) do
    forget(self, fixture)
  end
  body:destroy()
  return true
end

function Integration:defer(callback)
  assert(
    not self.closed and type(callback) == "function",
    "physics defer expects an open world and a function"
  )
  if self.stepping or self.native:isLocked() then
    self.deferred[#self.deferred + 1] = callback
  else
    callback()
  end
end

local function prune(self)
  -- Stock LÖVE bodies and joints remain directly accessible. If a caller
  -- destroys a fixture through the native API, drop its stale registration.
  for fixture in pairs(self.fixtures) do
    if fixture:isDestroyed() then
      forget(self, fixture)
    end
  end
end

function Integration:step(dt, out)
  unlocked(self)
  assert(not self.stepping and not self.draining, "physics step cannot be reentered")
  assert(finite(dt) and dt > 0, "physics step delta must be finite and positive")
  out = out or {}
  self.stepping = true
  self.pending, self.eventCount, self.callbackError = out, 0, nil
  self.callbackFailed = false
  local ok, problem = pcall(self.native.update, self.native, dt)
  self.pending = nil
  clearArray(out, self.eventCount + 1)
  if ok and self.callbackFailed then
    ok, problem = false, self.callbackError
  end
  self.callbackError, self.callbackFailed = nil, false
  -- The native world is unlocked here. Contact callbacks are safe to mutate
  -- physics directly; events contain typed fixture handles, not Contacts.
  if ok and self.onContact then
    for _, event in ipairs(out) do
      ok, problem = pcall(self.onContact, event)
      if not ok then
        break
      end
    end
  end
  self.stepping = false
  local deferred = self.deferred
  self.deferred = {}
  self.draining = true
  for _, callback in ipairs(deferred) do
    local success, err = pcall(callback)
    if not success and ok then
      ok, problem = false, err
    end
  end
  self.draining = false
  if not self.closed then
    prune(self)
  end
  if not ok then
    error(problem, 0)
  end
  return out
end

function Integration:inspect()
  unlocked(self)
  prune(self)
  return {
    fixtures = self.count,
    bodies = self.native:getBodyCount(),
    joints = self.native:getJointCount(),
  }
end

function Integration:drawDebug()
  unlocked(self)
  prune(self)
  love.graphics.push("all")
  for fixture in pairs(self.fixtures) do
    if fixture:isSensor() then
      love.graphics.setColor(1, 0.78, 0.25, 0.85)
    else
      love.graphics.setColor(0.25, 0.9, 0.85, 0.85)
    end
    local shape, body = fixture:getShape(), fixture:getBody()
    local kind = shape:getType()
    if kind == "circle" then
      local x, y = body:getWorldPoint(shape:getPoint())
      love.graphics.circle("line", x, y, shape:getRadius())
    elseif kind == "polygon" then
      love.graphics.polygon("line", body:getWorldPoints(shape:getPoints()))
    elseif kind == "edge" or kind == "chain" then
      love.graphics.line(body:getWorldPoints(shape:getPoints()))
    end
  end
  -- A hinge has coincident anchors. Skip degenerate lines and keep its pivot visible.
  love.graphics.setColor(1, 0.48, 0.27, 1)
  for _, joint in ipairs(self.native:getJoints()) do
    local ax, ay, bx, by = joint:getAnchors()
    if ax ~= bx or ay ~= by then
      love.graphics.line(ax, ay, bx, by)
      love.graphics.circle("fill", bx, by, 3)
    end
    love.graphics.circle("fill", ax, ay, 3)
  end
  love.graphics.pop()
end

function Integration:close()
  if self.closed then
    return
  end
  unlocked(self)
  assert(not self.stepping, "close physics after the step or use physics:defer")
  self.closed = true
  self.fixtures, self.deferred = {}, {}
  self.count = 0
  self.onContact, self.preSolve = nil, nil
  self.native:destroy()
end

return Physics
