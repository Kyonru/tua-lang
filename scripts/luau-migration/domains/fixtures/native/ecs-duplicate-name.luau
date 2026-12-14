--!strict
local First = ECS.component("Shared", { x = "number" })
local Second = ECS.component("Shared", { label = "string" })
local world = ECS.world()
local id = world:create()
local first = world:add(id, First, { x = 1 })
local second = world:add(id, Second, { label = "body" })
local system = ECS.system(world, { Second, First }, function(entity, label, position, dt)
  local text: string = label.label
  position.x += dt
  print(entity, text)
end)
return { first = first, second = second, system = system }
