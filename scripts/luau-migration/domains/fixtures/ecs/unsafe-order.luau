--!strict
local bridge = require("./bridge")
local Position = bridge.nested.components.Position
local Velocity = bridge.nested.components.Velocity
local world = ECS.world()

-- A homogeneous array union does not encode order. The naive projected
-- signature accepts this even though at runtime Velocity would arrive first.
return ECS.system(world, { Velocity, Position }, function(_, position, velocity, dt)
  position.x += velocity.dx * dt
end)
