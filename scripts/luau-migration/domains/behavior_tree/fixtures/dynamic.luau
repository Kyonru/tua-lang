--!strict
local tree = BehaviorTree.new(BehaviorTree.action(function(actor, dt)
  actor.health -= dt
  return "success"
end))
local runner = tree:instance({ health = 3, label = "actor" })
local hp: number = runner.context.health
local status = runner:update(0.1)
return hp, status
