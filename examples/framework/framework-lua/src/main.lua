-- Plain Lua uses the same optional runtimes through explicit imports.
local Screens = require("tuascreens")
local Scope = require("tuascope")
local Timer = require("tuatimer")
local FixedStep = require("tuafixedstep")
local Assets = require("tuaassets")

local stack = Screens.new()
local owner = Scope.new()
local assets = Assets.new("assets")
owner:defer(function()
  assets:close()
end)

local view, timers, simulation
local count = 0

local function step(dt)
  timers:update(dt)
end

local screen
screen = {
  enter = function(visit)
    view = assets:scope(visit:child(), "Clock")
    timers = Timer.new()
    simulation = FixedStep.new(120)
    count = 0
    timers:every(0.5, function()
      count = count + 1
    end)
    visit:defer(function()
      timers:clear()
      timers, simulation, view = nil, nil, nil
    end)
  end,
  update = function(dt)
    simulation:update(dt, step)
  end,
  draw = function()
    love.graphics.clear(0.08, 0.12, 0.16)
    love.graphics.setColor(0.82, 0.94, 0.95)
    love.graphics.setFont(view.manrope(24))
    love.graphics.print("Plain Lua clock: " .. count, 32, 50)
    love.graphics.setFont(view.manrope(16))
    love.graphics.print("R: restart the screen   Esc: quit", 32, 130)
  end,
  keypressed = function(key)
    if key == "r" then
      stack:reset(screen)
    elseif key == "escape" then
      love.event.quit()
    end
  end,
}

function love.load()
  love.window.setMode(480, 240)
  love.window.setTitle("Tua helpers from Lua")
  stack:switch(screen)
  if os.getenv("TUA_FRAMEWORK_LUA_SMOKE") == "1" then
    stack:update(0)
    for _ = 1, 60 do
      stack:update(1 / 60)
    end
    assert(count == 2)
    stack:draw()
    stack:reset(screen)
    assert(count == 0)
    stack:close()
    assert(#assets:inspect() == 0 and timers == nil)
    print("FRAMEWORK_LUA_NATIVE_OK")
    love.event.quit()
  end
end

function love.update(dt)
  stack:update(dt)
end

function love.draw()
  stack:draw()
end

function love.keypressed(key, scancode, repeated)
  stack:keypressed(key, scancode, repeated)
end

function love.quit()
  stack:close()
  owner:close()
end
