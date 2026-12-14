--!strict
local Hooks = require("brain")
local BT = require("tuabehavior")
local leaf = BT.action(
  function(actor, dt)
    actor.health -= dt
    return "success"
  end,
  Hooks.enter,
  function(actor, reason)
    print(actor.label, reason)
  end
)
local tree = BT.new(leaf)
local runner = tree:instance({ health = 3, label = "guard" })
return runner.context.health, runner.context.label
