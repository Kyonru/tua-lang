--!strict
type Actor = { health: string, label: string }
local leaf = BehaviorTree.action(function(actor: Actor)
  print(actor.health)
  return "success"
end)
local nodes = { BehaviorTree.wait(0.2), leaf }
return { nodes = nodes }
