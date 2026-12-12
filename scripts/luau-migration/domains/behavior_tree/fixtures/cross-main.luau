--!strict
local Brain = require("brain")
local tree = BehaviorTree.new(BehaviorTree.selector(Brain.nodes))
local runner = tree:instance({ health = 3, label = "actor" })
local hp: number = runner.context.health
return hp, runner.context.label
