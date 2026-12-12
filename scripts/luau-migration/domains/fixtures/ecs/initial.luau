--!strict
local Position = ECS.component("Position", { x = "number", y = "number" })
local Velocity = ECS.component("Velocity", { dx = "number", dy = "number", label = "string" })
local world = ECS.world()
local id = world:create()

local attached = world:add(id, Position, { x = 0, y = 1 })
local sameX: number = attached.x
local position = world:get(id, Position)
if position then
  position.y += 1
end

local readVelocity = world:reader(Velocity)
local velocity = readVelocity(id)
if velocity then
  local label: string = velocity.label
  print(label)
end

local system = ECS.system(world, { Position, Velocity }, function(entity, position, velocity, dt)
  position.x += velocity.dx * dt
  position.y += velocity.dy * dt
  local _: string = velocity.label
  print(entity)
end)

local query = world:query({ Position, Velocity })
query:each(function(entity, position, velocity)
  local x: number = position.x
  local label: string = velocity.label
  print(entity, x, label)
end)
system:update(1 / 60)
return sameX
