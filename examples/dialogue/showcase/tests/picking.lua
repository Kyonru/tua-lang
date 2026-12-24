-- Click the actual printed reply numbers, including during a scroll.
local host = require("__tua_replay_game")
local rows = {}
local original = love.graphics.print
local function setup()
  love.window.setMode(640, 420, { vsync = 0 })
  host.settings.mode = "radio"
  host.settings.reducedMotion = true
  host.player():start("decision")
  host.update(0)
  host.advance()
  host.settings.reducedMotion = false
  assert(host.player():snapshot().state == "awaiting_choice")
  love.graphics.print = function(text, x, y, ...)
    local index = type(text) == "string" and text:match("^0([1-4])$")
    if index then
      local _, top, _, height = love.graphics.getScissor()
      rows[tonumber(index)] = { x = x, y = y, top = top, bottom = top + height }
    end
    original(text, x, y, ...)
  end
end

local function click(i)
  local row = rows[i]
  love.mousepressed(row.x, row.y, 1)
end

local initial
local function beforeFrame(ctx)
  local frame = ctx.frame
  if frame == 3 then
    assert(rows[4].y >= rows[4].bottom)
    click(4)
    assert(host.player():snapshot().state == "awaiting_choice")
    assert(rows[1].y >= rows[1].top and rows[1].y < rows[1].bottom)
    love.keypressed("p")
    click(1)
    love.keypressed("down")
    love.wheelmoved(0, -1)
    assert(host.settings.selected == 1 and host.settings.scroll == 0)
    love.keypressed("p")
    love.keypressed("h")
    click(1)
    love.keypressed("down")
    assert(host.settings.selected == 1)
    love.keypressed("escape")
    love.keypressed("tab")
    click(1)
    love.keypressed("escape")
    assert(host.player():snapshot().state == "awaiting_choice")
    initial = host.settings.scroll
    love.wheelmoved(0, -1)
  elseif frame == 4 then
    assert(host.settings.scroll > initial and host.settings.scroll < initial + 58)
    assert(rows[2].y < rows[2].bottom)
    click(2)
    assert(host.settings.selected == 2 and host.player():snapshot().state == "awaiting_choice")
  elseif frame == 8 then
    love.wheelmoved(0, -5)
  elseif frame == 22 then
    assert(rows[1].y < rows[1].top)
    click(1)
    assert(host.player():snapshot().state == "awaiting_choice")
    love.keypressed("m")
    love.wheelmoved(0, 5)
    assert(host.settings.scroll == 0)
  elseif frame == 24 then
    love.wheelmoved(0, -5)
  elseif frame == 26 then
    assert(rows[4].y >= rows[4].top and rows[4].y < rows[4].bottom)
    click(4)
    assert(host.player():snapshot().nodeId == "hub")
    click(4)
  end
end
local function verify()
  love.graphics.print = original
  assert(host.player():snapshot().nodeId == "hub")
  print("SHOWCASE_PICK_OK clipped rows, animated wheel, disabled focus, modal blocking, click")
end
return { setup = setup, beforeFrame = beforeFrame, verify = verify }
