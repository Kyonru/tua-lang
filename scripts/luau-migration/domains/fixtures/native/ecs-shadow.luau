--!strict
local Position = ECS.component("Position", { x = "number" })
local world = ECS.world()
do
  local ECS = {
    component = function(name: string, schema: { value: string })
      return name .. schema.value
    end,
  }
  local text: string = ECS.component("custom", { value = "number" })
  print(text)
end
return world, Position
