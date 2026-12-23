local baton = {
  _VERSION = 'Baton v1.0.2',
  _DESCRIPTION = 'Input library for LOVE.',
  _URL = 'https://github.com/tesselode/baton',
  _LICENSE = [[
    MIT License

    Copyright (c) 2020 Andrew Minnich

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.
  ]]
}

-- Splits a source definition into type and value.
local function parseSource(source)
  return source:match '(.+):(.+)'
end

-- Splits an axis value into axis and direction.
local function parseAxis(value)
  return value:match '(.+)([%+%-])'
end

-- Splits a joystick hat value into hat number and direction.
local function parseHat(value)
  return value:match '(%d)(.+)'
end

local sourceFunction = { keyboardMouse = {}, joystick = {} }

function sourceFunction.keyboardMouse.key(key)
  return love.keyboard.isDown(key) and 1 or 0
end

function sourceFunction.keyboardMouse.sc(sc)
  return love.keyboard.isScancodeDown(sc) and 1 or 0
end

function sourceFunction.keyboardMouse.mouse(button)
  return love.mouse.isDown(tonumber(button)) and 1 or 0
end

function sourceFunction.joystick.axis(joystick, value)
  local axis, direction = parseAxis(value)
  value = tonumber(axis) and joystick:getAxis(tonumber(axis))
    or joystick:getGamepadAxis(axis)
  if direction == '-' then
    value = -value
  end
  return value > 0 and value or 0
end

function sourceFunction.joystick.button(joystick, button)
  if tonumber(button) then
    return joystick:isDown(tonumber(button)) and 1 or 0
  else
    return joystick:isGamepadDown(button) and 1 or 0
  end
end

function sourceFunction.joystick.hat(joystick, value)
  local hat, direction = parseHat(value)
  return joystick:getHat(hat) == direction and 1 or 0
end

local Player = {}
Player.__index = Player

function Player:_loadConfig(config)
  if not config then
    error('No config table provided', 4)
  end
  if not config.controls then
    error('No controls specified', 4)
  end
  config.pairs = config.pairs or {}
  config.deadzone = config.deadzone or .5
  config.squareDeadzone = config.squareDeadzone or false
  config.pointer = config.pointer or false
  self.config = config
end

function Player:_initPointer()
  self._pointerX, self._pointerY = love.mouse.getPosition()
  self._pointerDX = 0
  self._pointerDY = 0
  self.update = Player._updateWithPointer
end

function Player:_updatePointer()
  local x, y = love.mouse.getPosition()
  self._pointerDX = x - self._pointerX
  self._pointerDY = y - self._pointerY
  self._pointerX = x
  self._pointerY = y
end

function Player:_initControls()
  self._controls = {}
  for controlName, sources in pairs(self.config.controls) do
    self._controls[controlName] = {
      sources = sources,
      rawValue = 0,
      value = 0,
      down = false,
      downPrevious = false,
      pressed = false,
      released = false,
    }
  end
end

function Player:_initPairs()
  self._pairs = {}
  for pairName, controls in pairs(self.config.pairs) do
    self._pairs[pairName] = {
      controls = controls,
      rawX = 0,
      rawY = 0,
      x = 0,
      y = 0,
      down = false,
      downPrevious = false,
      pressed = false,
      released = false,
    }
  end
end

function Player:_init(config)
  self:_loadConfig(config)
  self:_initControls()
  self:_initPairs()
  self._activeDevice = 'none'
  if self.config.pointer then
    self:_initPointer()
  end
end

function Player:_setActiveDevice()
  if self._eventDevice then
    self._activeDevice = self._eventDevice
  end
  if self._activeDevice == 'joy' and not self.config.joystick then
    self._activeDevice = 'none'
  end
  for _, control in pairs(self._controls) do
    for _, source in ipairs(control.sources) do
      local sourceType, value = parseSource(source)
      if sourceFunction.keyboardMouse[sourceType] then
        if sourceFunction.keyboardMouse[sourceType](value) > self.config.deadzone then
          self._activeDevice = 'kbm'
          return
        end
      elseif self.config.joystick and sourceFunction.joystick[sourceType] then
        if sourceFunction.joystick[sourceType](self.config.joystick, value) > self.config.deadzone then
          self._activeDevice = 'joy'
        end
      end
    end
  end
end

function Player:_getControlRawValue(control)
  local rawValue = 0
  local buttons = self._buttons
  local multiple = #control.sources > 1
  for _, source in ipairs(control.sources) do
    local kind, name = parseSource(source)
    local keyboard = sourceFunction.keyboardMouse[kind]
    local controller = sourceFunction.joystick[kind]
    local value = 0
    -- A device change is not a release. Keep all forwarded bindings
    -- sampled, including a controller held while the mouse is moving.
    if keyboard and (self._tracksEvents or self._activeDevice == 'kbm') then
      value = keyboard(name)
    elseif
      controller
      and self.config.joystick
      and (self._tracksEvents or self._activeDevice == 'joy')
    then
      value = controller(self.config.joystick, name)
    end
    rawValue = rawValue + value
    -- Keep alternatives held before the first callback, including a stick
    -- that stays engaged while a player taps the keyboard.
    if multiple and value > 0 then
      if not buttons then
        buttons = {}
        self._buttons = buttons
      end
      buttons[source] = value
    end
  end
  return rawValue >= 1 and 1 or rawValue
end

function Player:_updateControls()
  local buttons = self._buttons
  if buttons then
    for source in pairs(buttons) do
      buttons[source] = nil
    end
  end
  if self._pendingX then
    self._wheelX, self._wheelY = self._pendingX, self._pendingY
    self._pendingX, self._pendingY = 0, 0
  end
  for _, control in pairs(self._controls) do
    control.rawValue = self:_getControlRawValue(control)
    control.value = control.rawValue >= self.config.deadzone and control.rawValue or 0
    control.downPrevious = control.down
    control.down = control.value > 0
    control.pressed = control.down and not control.downPrevious
    control.released = control.downPrevious and not control.down
  end
end

local function pairValues(config, l, r, u, d)
  local x, y = r - l, d - u
  local len = math.sqrt(x ^ 2 + y ^ 2)
  if len > 1 then
    x, y = x / len, y / len
  end
  if config.squareDeadzone then
    return x, y, math.abs(x) > config.deadzone and x or 0, math.abs(y) > config.deadzone and y or 0
  end
  return x, y, len > config.deadzone and x or 0, len > config.deadzone and y or 0
end

-- Keep event edges separate from the published frame. A burst of events
-- needs only two flags per action, regardless of how many taps it contains.
local function recordEdge(state, down)
  local previous = state.eventDown
  if previous == nil then
    previous = state.down
  end
  if down ~= previous then
    if down then
      state.eventPressed = true
    else
      state.eventReleased = true
    end
  end
  state.eventDown = down
end

local function publishEdges(state)
  if state.eventDown ~= nil then
    recordEdge(state, state.down)
    state.pressed = state.eventPressed == true
    state.released = state.eventReleased == true
    state.eventDown, state.eventRaw = nil, nil
    state.eventPressed, state.eventReleased = nil, nil
  end
end

-- Polling here could see a later event in the same batch. Use the last
-- snapshot plus the callbacks so far to distinguish overlapping bindings.
local function remainingValue(control, buttons)
  local value = 0
  for _, source in ipairs(control.sources) do
    value = value + (buttons[source] or 0)
  end
  return math.min(value, 1)
end

local function matches(source, binding, alias)
  if type(alias) == 'number' then
    local kind, name = parseSource(source)
    return kind == binding and tonumber(name) == alias
  end
  return source == binding or source == alias
end

local function forward(self, device, value, binding, alias)
  local buttons = self._buttons
  local matched = false
  for _, control in pairs(self._controls) do
    local affected = false
    for _, source in ipairs(control.sources) do
      if matches(source, binding, alias) then
        if not buttons then
          buttons = {}
          self._buttons = buttons
        end
        buttons[source] = value
        affected = true
      end
    end
    if affected then
      matched = true
      local raw = value == 1 and 1 or remainingValue(control, buttons)
      control.eventRaw = raw
      recordEdge(control, raw > 0 and raw >= self.config.deadzone)
    end
  end
  if not matched then
    return
  end
  self._tracksEvents = true
  self._hasEvents = true
  if value > self.config.deadzone then
    self._eventDevice = device
  end
  for _, pair in pairs(self._pairs) do
    local names = pair.controls
    local l, r = self._controls[names[1]], self._controls[names[2]]
    local u, d = self._controls[names[3]], self._controls[names[4]]
    if l.eventRaw or r.eventRaw or u.eventRaw or d.eventRaw then
      local _, _, x, y = pairValues(
        self.config,
        l.eventRaw or l.rawValue,
        r.eventRaw or r.rawValue,
        u.eventRaw or u.rawValue,
        d.eventRaw or d.rawValue
      )
      recordEdge(pair, x ~= 0 or y ~= 0)
    end
  end
end

function Player:keypressed(key, scancode, repeated)
  if not repeated then
    forward(self, 'kbm', 1, 'key:' .. key, scancode and 'sc:' .. scancode)
  end
end

function Player:keyreleased(key, scancode)
  forward(self, 'kbm', 0, 'key:' .. key, scancode and 'sc:' .. scancode)
end

function Player:mousepressed(button)
  forward(self, 'kbm', 1, 'mouse', button)
end

function Player:mousereleased(button)
  forward(self, 'kbm', 0, 'mouse', button)
end

function Player:gamepadpressed(joystick, button)
  if joystick and joystick == self.config.joystick then
    forward(self, 'joy', 1, 'button:' .. button)
  end
end

function Player:gamepadreleased(joystick, button)
  if joystick and joystick == self.config.joystick then
    forward(self, 'joy', 0, 'button:' .. button)
  end
end

-- LÖVE names mapped buttons and numbers raw joystick buttons.
function Player:joystickpressed(joystick, button)
  if joystick and joystick == self.config.joystick then
    forward(self, 'joy', 1, 'button', button)
  end
end

function Player:joystickreleased(joystick, button)
  if joystick and joystick == self.config.joystick then
    forward(self, 'joy', 0, 'button', button)
  end
end

local function scroll(self, binding)
  forward(self, 'kbm', 1, binding)
  forward(self, 'kbm', 0, binding)
end

function Player:wheelmoved(x, y)
  if x == 0 and y == 0 then
    return
  end
  self._pendingX = (self._pendingX or 0) + x
  self._pendingY = (self._pendingY or 0) + y
  if x ~= 0 then
    scroll(self, x > 0 and 'wheel:right' or 'wheel:left')
  end
  if y ~= 0 then
    scroll(self, y > 0 and 'wheel:up' or 'wheel:down')
  end
end

function Player:wheelDelta()
  return self._wheelX or 0, self._wheelY or 0
end

-- One set of wrappers per LÖVE instance. Keep the original arguments and
-- return values intact, including coordinates and the touch flag on clicks.
local callbacks = {
  'keypressed',
  'keyreleased',
  'mousepressed',
  'mousereleased',
  'gamepadpressed',
  'gamepadreleased',
  'joystickpressed',
  'joystickreleased',
  'wheelmoved',
}
local attached

local function wrap(players, name, previous)
  local mouse = name == 'mousepressed' or name == 'mousereleased'
  return function(...)
    for player in pairs(players) do
      if mouse then
        player[name](player, select(3, ...))
      else
        player[name](player, ...)
      end
    end
    if previous then
      return previous(...)
    end
  end
end

function Player:attach()
  if not attached then
    local players = setmetatable({}, { __mode = 'k' })
    attached = { players = players, previous = {}, wrappers = {} }
    for _, name in ipairs(callbacks) do
      attached.previous[name] = love[name]
      local callback = wrap(players, name, love[name])
      attached.wrappers[name] = callback
      love[name] = callback
    end
  end
  self._tracksEvents = true
  self._attached = true
  attached.players[self] = true
end

function Player:detach()
  if not attached or not attached.players[self] then
    return
  end
  self._attached, self._tracksEvents = nil, nil
  attached.players[self] = nil
  if not next(attached.players) then
    for _, name in ipairs(callbacks) do
      if love[name] == attached.wrappers[name] then
        love[name] = attached.previous[name]
      end
    end
    attached = nil
  end
end

function Player:_updatePairs()
  for _, pair in pairs(self._pairs) do
    local l = self._controls[pair.controls[1]].rawValue
    local r = self._controls[pair.controls[2]].rawValue
    local u = self._controls[pair.controls[3]].rawValue
    local d = self._controls[pair.controls[4]].rawValue
    pair.rawX, pair.rawY, pair.x, pair.y = pairValues(self.config, l, r, u, d)
    pair.downPrevious = pair.down
    pair.down = pair.x ~= 0 or pair.y ~= 0
    pair.pressed = pair.down and not pair.downPrevious
    pair.released = not pair.down and pair.downPrevious
  end
  if self._hasEvents then
    self._hasEvents = nil
    self._eventDevice = nil
    for _, control in pairs(self._controls) do
      publishEdges(control)
    end
    for _, pair in pairs(self._pairs) do
      publishEdges(pair)
    end
  end
end

function Player:update()
  self:_setActiveDevice()
  self:_updateControls()
  self:_updatePairs()
end

function Player:_updateWithPointer()
  self:_updatePointer()
  if self._pointerDX ~= 0 or self._pointerDY ~= 0 then
    self._activeDevice = 'kbm'
  else
    self:_setActiveDevice()
  end
  self:_updateControls()
  self:_updatePairs()
end

-- Sample into a separate player only on entry. If another player fails
-- to poll, the current visit still owns all its buffered input.
function Player:_prepareScreenInput()
  local sample = setmetatable({
    config = self.config,
    update = self.update,
    _activeDevice = self._activeDevice,
    _pointerX = self._pointerX,
    _pointerY = self._pointerY,
    _tracksEvents = true,
  }, Player)
  sample:_initControls()
  sample:_initPairs()
  sample:update()
  return sample
end

-- Baseline held values on entry without publishing any transition edges.
function Player:_screenInput(active, sample)
  if sample then
    self._controls, self._pairs = sample._controls, sample._pairs
    self._activeDevice, self._buttons = sample._activeDevice, sample._buttons
    self._pointerX, self._pointerY = sample._pointerX, sample._pointerY
  elseif active then
    self._tracksEvents = true
    self:update()
  else
    self._activeDevice = 'none'
    self._buttons = nil
  end
  self._hasEvents, self._eventDevice = nil, nil
  self._pendingX, self._pendingY = nil, nil
  self._wheelX, self._wheelY = nil, nil
  self._pointerDX, self._pointerDY = 0, 0
  for _, control in pairs(self._controls) do
    if not active then
      control.rawValue, control.value, control.down = 0, 0, false
    end
    control.pressed, control.released = false, false
    control.eventDown, control.eventRaw = nil, nil
    control.eventPressed, control.eventReleased = nil, nil
  end
  for _, pair in pairs(self._pairs) do
    if not active then
      pair.rawX, pair.rawY, pair.x, pair.y, pair.down = 0, 0, 0, 0, false
    end
    pair.pressed, pair.released = false, false
    pair.eventDown, pair.eventPressed, pair.eventReleased = nil, nil, nil
  end
end

function Player:pointer()
  if not self.config.pointer then
    error('Pointer tracking is not enabled for this input', 2)
  end
  return self._pointerX, self._pointerY
end

function Player:pointerDelta()
  if not self.config.pointer then
    error('Pointer tracking is not enabled for this input', 2)
  end
  return self._pointerDX, self._pointerDY
end

function Player:getRaw(name)
  if self._pairs[name] then
    return self._pairs[name].rawX, self._pairs[name].rawY
  elseif self._controls[name] then
    return self._controls[name].rawValue
  else
    error('No control with name "' .. name .. '" defined', 3)
  end
end

function Player:get(name)
  if self._pairs[name] then
    return self._pairs[name].x, self._pairs[name].y
  elseif self._controls[name] then
    return self._controls[name].value
  else
    error('No control with name "' .. name .. '" defined', 3)
  end
end

function Player:down(name)
  if self._pairs[name] then
    return self._pairs[name].down
  elseif self._controls[name] then
    return self._controls[name].down
  else
    error('No control with name "' .. name .. '" defined', 3)
  end
end

function Player:pressed(name)
  if self._pairs[name] then
    return self._pairs[name].pressed
  elseif self._controls[name] then
    return self._controls[name].pressed
  else
    error('No control with name "' .. name .. '" defined', 3)
  end
end

function Player:released(name)
  if self._pairs[name] then
    return self._pairs[name].released
  elseif self._controls[name] then
    return self._controls[name].released
  else
    error('No control with name "' .. name .. '" defined', 3)
  end
end

function Player:getActiveDevice()
  return self._activeDevice
end

function baton.new(config)
  local player = setmetatable({}, Player)
  player:_init(config)
  return player
end

return baton
