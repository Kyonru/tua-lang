--!strict
type Actor = { health: number, label: string }
local bt = BehaviorTree
local tree = bt.new(bt.reactiveSelector({
  bt.sequence({
    bt.condition(function(actor: Actor, dt)
      return actor.health > dt
    end),
    bt.repeatN(
      2,
      bt.invert(bt.action(function(actor: Actor, dt)
        actor.health -= dt
        return "success"
      end))
    ),
  }),
  bt.wait(1),
  bt.action(function()
    return "running"
  end),
}))
local runner = tree:instance({ health = 5, label = "guard" })
local hp: number = runner.context.health
local name: string = runner.context.label
local status = runner:update(0.1)
runner:cancel()
return hp, name, status
