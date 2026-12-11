--!strict
local leaf = BehaviorTree.wait(0.1)
BehaviorTree.sequence({})
BehaviorTree.sequence({ x = leaf })
BehaviorTree.sequence({ [2] = leaf })
BehaviorTree.sequence({ false })
BehaviorTree.wait(-1)
BehaviorTree.repeatN(0, leaf)
BehaviorTree.condition(function(actor)
  return "wrong"
end)
BehaviorTree.action("not callable")
