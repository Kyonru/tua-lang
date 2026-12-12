--!strict
local bridge = require("./bridge")
local game = bridge.nested.game
local menu = bridge.nested.menu

type Player = { hp: number, name: string }
local player: Player = { hp = 10, name = "Ada" }

-- Explicit schema is a different event on this same bus.
game:declare("player.hit", function(target: Player, damage: number) end)
local handler = game:on("player.hit", function(target, damage)
  target.hp -= damage
  local name: string = target.name
  print(name)
end)
game:emit("player.hit", player, 4)
game:off("player.hit", handler)

-- These callbacks have no author-written annotations; the known emitters
-- in emitters.luau provide the schema in the analysis-only projection.
game:on("changed", function(dead, amount)
  local isDead: boolean = dead
  local total: number = amount + 1
  print(isDead, total)
end)
menu:once("changed", function(reason)
  local text: string = reason
  print(text)
end)
return true
