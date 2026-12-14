--!strict
local Position = ECS.component("Position", { x = "number", y = "number" })
local Velocity = ECS.component("Velocity", { dx = "number", dy = "number", label = "string" })
return { Position = Position, Velocity = Velocity }
