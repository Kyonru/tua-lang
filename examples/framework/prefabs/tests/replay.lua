local workshop = require("__tua_replay_game")
local first = workshop.current()
local stencil = first.level.crates[1].stencil
local changes = 0
local function count()
  changes = changes + 1
end
for _, plate in ipairs(first.level.plates) do
  plate.pad.events:on("changed", count)
end

local function switch(context)
  context.key("space", true)
  context.key("space", false)
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 1 then
    context.key("a", true)
  elseif frame == 49 then
    context.key("a", false)
    context.key("tab", true)
  elseif frame == 64 then
    context.key("tab", false)
    context.key("d", true)
  elseif frame == 160 then
    context.key("d", false)
  elseif frame == 164 then
    switch(context)
    context.key("d", true)
  elseif frame == 227 then
    -- Park in the east gate and walk the other courier off the plate.
    context.key("d", false)
    switch(context)
    context.key("a", true)
  elseif frame == 247 then
    context.key("a", false)
    switch(context)
  elseif frame == 249 then
    context.key("d", true)
  elseif frame == 264 then
    context.key("d", false)
  elseif frame == 270 then
    context.key("r", true)
    context.key("r", false)
  end
end

local function afterFrame(context)
  local frame = context.frame
  local current = workshop.current()
  if frame == 248 then
    assert(math.abs(current.player().x - 534) < 0.01, "parked courier was displaced")
    assert(changes == 4, "expected the last occupant to release the plate")
  end
  if frame == 265 then
    assert(current.player().x > 560, "second courier could not pass the gate")
    assert(changes == 4, "unexpected extra switch event")
  end
  if frame == 48 or frame == 62 or frame == 160 or frame == 248 or frame == 265 then
    local west = frame < 100
    for _, door in pairs(current.level.doors) do
      assert(door.isOpen() == (frame ~= 265 and (door.x < 320) == west), "wrong gate")
    end
    assert(changes == (west and 1 or frame == 160 and 3 or 4), "extra simulation event")
  end
end

local function verify()
  local current = workshop.current()
  assert(first.life:isClosed() and not current.life:isClosed())
  assert(current.level.crates[1].stencil == stencil)
  assert(#workshop.assets:inspect() == 1)
  assert(workshop.assets:inspect()[1].owners == 1)
  assert(current.level.enemies[1].id == first.level.enemies[1].id)
  assert(current.player().x == 310)
end

return { beforeFrame = beforeFrame, afterFrame = afterFrame, verify = verify }
