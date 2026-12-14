--!strict
local BT = require("tuabehavior")
type Actor = { health: number, label: string }
local leaf = BT.action(function(actor, dt)
  actor.health -= dt
  return "success"
end, function(actor: Actor)
  actor.health = 4
end, function(actor, reason)
  print(actor.label, reason)
end)
local nodes = { BT.wait(0.1), leaf }
local tree = BT.new(BT.selector(nodes))
local runner = tree:instance({ health = 5, label = "enemy" })
return runner.context.health, runner.context.label
