local Screens = require("tuascreens")
local stack = Screens.new()
local events = {}
local live = 0
local function record(name)
  events[#events + 1] = name
end

local game = {
  init = function()
    record("init")
  end,
  enter = function(visit, level, optional, count)
    assert(level == "harbor" and optional == nil and count == 2)
    record("enter")
    live = live + 1
    visit:defer(function()
      live = live - 1
      record("first cleanup")
    end)
    visit:defer(function()
      record("second cleanup")
    end)
  end,
  pause = function()
    record("pause")
  end,
  resume = function()
    record("resume")
  end,
  leave = function(visit)
    assert(not visit:isClosed())
    record("leave")
  end,
  destroy = function()
    record("destroy")
  end,
  update = function(dt)
    assert(dt == 0.25)
    record("game update")
  end,
  draw = function()
    record("game draw")
  end,
  keypressed = function()
    record("game key")
  end,
}

local overlay = {
  drawBelow = true,
  draw = function()
    record("overlay draw")
  end,
  update = function()
    record("overlay update")
  end,
  inputBelow = true,
  keypressed = function()
    stack:pop()
  end,
}

stack:switch(game, "harbor", nil, 2)
stack:push(overlay)
stack:update(0.25)
assert(events[#events] == "pause", "the update in the frame of a change is skipped")
stack:update(0.25)
stack:draw()
stack:keypressed("escape", "escape", false)
assert(stack:current() == game and stack:depth() == 1)
assert(table.concat(events, ",") == "init,enter,pause,overlay update,game draw,overlay draw,resume")

game.update = function()
  record("reloaded update")
end
stack:update(0.25)
assert(events[#events] == "resume", "a resumed screen waits for the next frame too")
stack:update(0.25)
assert(events[#events] == "reloaded update")

local broken = {
  enter = function(visit)
    visit:defer(function()
      record("rollback")
    end)
    error("enter failure")
  end,
}
assert(not pcall(stack.switch, stack, broken))
assert(stack:current() == game and live == 1 and events[#events] == "rollback")
assert(not pcall(stack.push, stack, broken))
assert(stack:current() == game and events[#events] == "resume")
assert(not pcall(stack.push, stack, game))
stack:switch(game, "harbor", nil, 2)
assert(stack:depth() == 1 and live == 1)

local other = Screens.new()
local independent = {
  enter = function()
    record("independent")
  end,
}
other:switch(independent)
assert(other:current() == independent and stack:current() == game)
other:close()
assert(other:depth() == 0 and other:current() == nil)

local menu = {}
for _ = 1, 100 do
  stack:switch(menu)
  assert(live == 0)
  assert(events[#events - 2] == "leave")
  assert(events[#events - 1] == "second cleanup")
  assert(events[#events] == "first cleanup")
  stack:switch(game, "harbor", nil, 2)
  assert(live == 1)
end

local lastVisit
local failingCleanup = {
  enter = function(visit)
    lastVisit = visit
    visit:defer(function()
      record("survived cleanup")
    end)
    visit:defer(function()
      error("cleanup failure")
    end)
  end,
  leave = function()
    error("leave failure")
  end,
}
stack:push(failingCleanup)
local ok, failure = pcall(stack.pop, stack)
assert(
  not ok and failure:find("leave failure", 1, true) and failure:find("cleanup failure", 1, true)
)
assert(lastVisit:isClosed() and stack:current() == game)
assert(events[#events - 1] == "survived cleanup" and events[#events] == "resume")
assert(not pcall(lastVisit.defer, lastVisit, function() end))

local reentrant = {
  enter = function()
    stack:pop()
  end,
}
assert(not pcall(stack.push, stack, reentrant))
assert(stack:current() == game)
stack:close()
stack:close()
assert(live == 0 and stack:depth() == 0 and events[#events] == "destroy")
assert(not pcall(stack.push, stack, menu))
local initializations = 0
for _, name in ipairs(events) do
  if name == "init" then
    initializations = initializations + 1
  end
end
assert(initializations == 1)

local initCount = 0
local failingInit = {
  init = function()
    error("init failure")
  end,
  destroy = function()
    initCount = initCount + 1
  end,
}
local recovery = Screens.new()
assert(not pcall(recovery.switch, recovery, failingInit))
assert(initCount == 1 and recovery:depth() == 0)
recovery:switch(menu)
recovery:pop()
recovery:destroy(menu)
recovery:close()

local propagation = Screens.new()
local topUpdates = 0
local bottom = {
  update = function()
    propagation:pop()
  end,
}
local top = {
  updateBelow = true,
  update = function()
    topUpdates = topUpdates + 1
  end,
}
propagation:push(bottom)
propagation:push(top)
propagation:update(0.1)
assert(propagation:current() == top)
propagation:update(0.1)
assert(topUpdates == 0 and propagation:current() == bottom)
propagation:close()

-- One press, delivered as an event and as a polled edge, acts in one screen.
local function pressOnce(open)
  local screens = Screens.new()
  local down, pressed = false, false
  local shots, typed = 0, {}
  local play = {
    update = function()
      if pressed then
        shots = shots + 1
      end
    end,
    textinput = function(text)
      typed[#typed + 1] = text
    end,
  }
  local title = {
    update = function()
      if open == "update" and pressed then
        screens:switch(play)
      end
    end,
    keypressed = function()
      if open == "event" then
        screens:switch(play)
      end
    end,
  }
  local function frame(key)
    if key and not down then
      screens:keypressed(key, key, false)
      if open == "host" and screens:current() == title then
        screens:switch(play)
      end
      screens:textinput(key)
    end
    pressed = key ~= nil and not down
    down = key ~= nil
    screens:update(0.1)
  end
  screens:switch(title)
  frame()
  frame("n")
  frame("n")
  assert(screens:current() == play and shots == 0 and #typed == 0, open)
  frame()
  frame("m")
  assert(shots == 1 and table.concat(typed) == "m", open)
  -- Text from a second key still arrives in the frame of the change.
  screens:keypressed("a", "a", false)
  screens:push(title)
  screens:pop()
  screens:keypressed("b", "b", false)
  screens:textinput("b")
  assert(table.concat(typed) == "mb", open)
end
pressOnce("event")
pressOnce("host")
pressOnce("update")

-- Reset leaves every visit from the top, whether or not the destination is open.
local order = {}
local function named(name)
  return {
    enter = function(visit, round)
      order[#order + 1] = name .. " enter" .. (round and " " .. round or "")
      visit:defer(function()
        order[#order + 1] = name .. " cleanup"
      end)
    end,
    resume = function()
      order[#order + 1] = name .. " resume"
    end,
    leave = function()
      order[#order + 1] = name .. " leave"
    end,
  }
end
local home, level, menuOverlay = named("home"), named("level"), named("menu")
local flow = Screens.new()
flow:reset(level, 1)
flow:push(menuOverlay)
order = {}
flow:reset(home)
assert(flow:depth() == 1 and flow:current() == home)
assert(table.concat(order, ",") == "home enter,menu leave,menu cleanup,level leave,level cleanup")
flow:switch(level, 2)
flow:push(menuOverlay)
order = {}
flow:reset(level, 3)
assert(flow:depth() == 1 and flow:current() == level)
assert(
  table.concat(order, ",") == "menu leave,menu cleanup,level leave,level cleanup,level enter 3"
)
flow:push(menuOverlay)
local badEntry = {
  enter = function()
    error("entry failed")
  end,
}
assert(not pcall(flow.reset, flow, badEntry))
assert(flow:depth() == 2 and flow:current() == menuOverlay)
assert(not pcall(flow.reset, flow, nil))
assert(flow:depth() == 2)
local openMessage = select(2, pcall(flow.switch, flow, level))
assert(openMessage:find("use reset", 1, true))
flow:close()

-- A resize reaches every open screen, bottom to top. Focus stays with the top
-- screen, so a game that pauses on lost focus is not asked to pause twice.
local window = Screens.new()
local sizes = {}
local function sized(name, extra)
  local screen = extra or {}
  screen.resize = screen.resize
    or function(width, height)
      sizes[#sizes + 1] = name .. " " .. width .. "x" .. height
    end
  return screen
end
local windowPause = sized("pause")
local dialog = sized("dialog")
local windowGame = sized("game", {
  focus = function(focused)
    if not focused then
      window:push(windowPause)
    end
  end,
})
window:resize(1, 1)
window:switch(windowGame)
window:focus(false)
window:focus(true)
window:focus(false)
assert(window:depth() == 2 and window:current() == windowPause)
window:push(dialog)
window:resize(800, 600)
assert(table.concat(sizes, ",") == "game 800x600,pause 800x600,dialog 800x600")
-- Screens that a resize callback closes are skipped, and the rest still hear it.
sizes = {}
windowGame.resize = function(width)
  sizes[#sizes + 1] = "game " .. width
  window:pop()
end
window:resize(640, 480)
assert(window:current() == windowPause)
assert(table.concat(sizes, ",") == "game 640,pause 640x480")
window:close()

-- Finished screens can be collected, unless a destroy hook still has to run.
local churn = Screens.new()
local collected = setmetatable({}, { __mode = "k" })
local destroyed = 0
for index = 1, 50 do
  local fresh = {
    init = function() end,
    draw = function()
      return index
    end,
  }
  collected[fresh] = true
  churn:switch(fresh)
end
churn:switch({
  destroy = function()
    destroyed = destroyed + 1
  end,
})
local reloaded = {}
churn:switch(reloaded)
reloaded.destroy = function()
  destroyed = destroyed + 1
end
churn:switch({})
reloaded = nil
collectgarbage()
collectgarbage()
assert(next(collected) == nil, "finished screens are still held")
churn:close()
assert(destroyed == 2)

-- A visit hands out child scopes that close when the visit ends. A screen
-- cannot close its visit early; only its stack ends it.
local scoped = Screens.new()
local resourcesClosed = 0
local enteredVisit
scoped:switch({
  enter = function(visit)
    enteredVisit = visit
    assert(visit.close == nil, "a screen cannot close its visit")
    local resources = visit:child()
    resources:defer(function()
      resourcesClosed = resourcesClosed + 1
    end)
    local early = visit:child()
    early:close()
    assert(early:isClosed() and not visit:isClosed())
  end,
})
assert(resourcesClosed == 0)
scoped:switch({})
assert(resourcesClosed == 1 and enteredVisit:isClosed())
local childOk, childMessage = pcall(enteredVisit.child, enteredVisit)
assert(not childOk and childMessage:find("screen visit is closed", 1, true), childMessage)
scoped:close()

-- A screen marked leaveFirst leaves, with its cleanup, before the next enters.
local orderedStack = Screens.new()
local steps = {}
local function tracked(name, leaveFirst)
  return {
    leaveFirst = leaveFirst,
    enter = function(visit)
      steps[#steps + 1] = name .. " enter"
      visit:defer(function()
        steps[#steps + 1] = name .. " cleanup"
      end)
    end,
    leave = function()
      steps[#steps + 1] = name .. " leave"
    end,
    pause = function()
      steps[#steps + 1] = name .. " pause"
    end,
    resume = function()
      steps[#steps + 1] = name .. " resume"
    end,
  }
end
local heavy = tracked("heavy", true)
local light = tracked("light", false)
orderedStack:switch(heavy)
steps = {}
orderedStack:switch(light)
assert(table.concat(steps, ",") == "heavy leave,heavy cleanup,light enter", table.concat(steps, ","))
steps = {}
orderedStack:switch(heavy)
assert(table.concat(steps, ",") == "heavy enter,light leave,light cleanup", table.concat(steps, ","))

-- Reset leaves every open visit first when any of them is marked.
local overlay = tracked("overlay", false)
orderedStack:push(overlay)
steps = {}
orderedStack:reset(light)
assert(
  table.concat(steps, ",") == "overlay leave,overlay cleanup,heavy leave,heavy cleanup,light enter",
  table.concat(steps, ",")
)
orderedStack:close()

-- After leaving first, a failed entry resumes the screen below.
local recoverStack = Screens.new()
local below = tracked("below", false)
recoverStack:switch(below)
recoverStack:push(tracked("top", true))
steps = {}
local leaveOk, leaveMessage = pcall(recoverStack.switch, recoverStack, {
  enter = function()
    error("destination failed")
  end,
})
assert(not leaveOk and leaveMessage:find("destination failed", 1, true), leaveMessage)
assert(table.concat(steps, ",") == "top leave,top cleanup,below resume", table.concat(steps, ","))
assert(recoverStack:current() == below and recoverStack:depth() == 1)
recoverStack:close()

-- Screens sharing a resource: the old screen clears it on leave, and the next
-- screen's entry survives only when the old screen leaves first.
for _, leaveFirst in ipairs({ false, true }) do
  local shared = {}
  local sharedStack = Screens.new()
  local first = {
    leaveFirst = leaveFirst,
    enter = function(visit)
      visit:defer(function()
        for key in pairs(shared) do
          shared[key] = nil
        end
      end)
    end,
  }
  sharedStack:switch(first)
  sharedStack:switch({
    enter = function()
      shared.spawner = true
    end,
  })
  assert((shared.spawner == true) == leaveFirst)
  sharedStack:close()
end

print("Screen lifecycle checks passed")
