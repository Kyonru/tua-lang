--!strict
type Actor = { health: string, label: string }
local function enter(actor: Actor)
  actor.health = "full"
end
return { enter = enter }
