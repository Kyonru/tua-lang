--!strict
local bridge = require("./bridge")
local Position = bridge.nested.components.Position
local Velocity = bridge.nested.components.Velocity
local world = ECS.world()
local id = world:create()
world:add(id, Position, { x = "invalid", y = 1 })
local optional = world:get(id, Position)
local bad = optional.x
local system = ECS.system(world, { Position, Velocity }, function(entity, position, velocity, dt)
  position.dx += dt
  local wrong: number = velocity.label
  print(entity, wrong)
end)
return { bad = bad, system = system }
