--!strict
local nodes = {
  BehaviorTree.action(function(actor: { health: number })
    return "success"
  end),
  BehaviorTree.condition(function(actor: { label: string })
    return true
  end),
}
local tree = BehaviorTree.new(BehaviorTree.selector(nodes))
return tree
