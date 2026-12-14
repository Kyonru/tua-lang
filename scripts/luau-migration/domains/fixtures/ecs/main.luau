--!strict
local bridge = require("./bridge")
local Position = bridge.nested.components.Position
local Velocity = bridge.nested.components.Velocity
local world = ECS.world()
local id = world:create()
local attached = world:add(id, Position, { x = 0, y = 1 })
local sameX: number = attached.x
local position = world:get(id, Position)
if position then
  position.y += 1
end

local readVelocity = world:reader(Velocity)
local function findVelocity(entity: number)
  local velocity = readVelocity(entity)
  if velocity and velocity.dx < 0 then
    return nil
  end
  return velocity
end
local velocity = findVelocity(id)
if velocity then
  local label: string = velocity.label
  print(label)
end

local system = ECS.system(world, { Position, Velocity }, function(entity, position, velocity, dt)
  position.x += velocity.dx * dt
  position.y += velocity.dy * dt
  local label: string = velocity.label
  print(entity, label)
end)
local query = world:query({ Position, Velocity })
query:each(function(entity, position, velocity)
  local x: number = position.x
  local label: string = velocity.label
  print(entity, x, label)
end)

-- Reversing the list must reverse the inferred callback parameter shapes.
local reverse = ECS.system(world, { Velocity, Position }, function(entity, velocity, position, dt)
  position.x += velocity.dx * dt
  print(entity, velocity.label)
end)
local reverseQuery = world:query({ Velocity, Position })
reverseQuery:each(function(entity, velocity, position)
  local _: number = position.y
  print(entity, velocity.label)
end)

system:update(1 / 60)
reverse:update(1 / 60)

local removed = world:remove(id, Position)
if removed then
  print(removed.x)
end
return { readVelocity = readVelocity, findVelocity = findVelocity, sameX = sameX }
