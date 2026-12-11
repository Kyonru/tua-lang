export type Actor = { hp: number, name: string }
local function identity<T>(value: T): T
  return value
end
local actor: Actor = identity({ hp = 4, name = "A" })
return actor.hp
