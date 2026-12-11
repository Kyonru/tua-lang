--!strict
type Actor = { health: number, label: string }
local function enter(actor: Actor)
  actor.health = 2
end
return { enter = enter }
