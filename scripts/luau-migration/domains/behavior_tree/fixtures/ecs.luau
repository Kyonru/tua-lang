--!strict
type Actor = { health: number, label: string }
type Runner = BehaviorRunner<Actor>
local Brain = ECS.component("Brain", { context = "Actor", runner = "Runner" })
local world = ECS.world()
local tree = BehaviorTree.new(BehaviorTree.action(function(actor: Actor, dt)
  actor.health -= dt
  return "success"
end))
local entity = world:create()
local actor: Actor = { health = 5, label = "guard" }
world:add(entity, Brain, { context = actor, runner = tree:instance(actor) })
local system = ECS.system(world, { Brain }, function(_, brain, dt)
  brain.context.health -= dt
  local status = brain.runner:update(dt)
  print(brain.runner.context.label, status)
end)
system:update(0.1)
return world, tree
