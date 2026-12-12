--!strict
type Actor = { health: number, label: string }
local leaf = BehaviorTree.action(function(actor: Actor)
  actor.health -= 1
  return "success"
end)
local nodes = { BehaviorTree.wait(0.2), leaf }
return { nodes = nodes }
