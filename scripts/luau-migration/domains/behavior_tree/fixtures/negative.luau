--!strict
type Actor = { health: number }
local bt = BehaviorTree
local leaf = bt.action(function(actor: Actor)
  return "success"
end)
local tree = bt.new(leaf)
tree:instance({ health = "bad" })
local runner = tree:instance({ health = 5 })
runner.context.health = "bad"
tree:setRoot(bt.action(function(actor: { label: string })
  return "success"
end))
bt.sequence({
  leaf,
  bt.condition(function(actor: { label: string })
    return true
  end),
})
bt.action(function(actor: Actor)
  return "wrong"
end)
bt.action(function(actor: Actor)
  return "success"
end, function(actor: { health: string }) end)
return runner
