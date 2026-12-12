--!strict
local BehaviorTree = {
  new = function(value: string): string
    return value
  end,
}
local value: string = BehaviorTree.new("shadow")
return value
