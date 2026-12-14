--!strict
type Point = { x: number, y: number }
local Body = ECS.component("Body", { position = "Point", label = "string" })
local world = ECS.world()
local id = world:create()
local value = world:add(id, Body, { position = { x = 1, y = 2 }, label = "body" })
local x: number = value.position.x
return x
