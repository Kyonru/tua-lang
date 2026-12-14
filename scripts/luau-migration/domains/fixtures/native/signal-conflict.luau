--!strict
local bridge = require("./bridge")
local game = bridge.nested.game
game:declare("player.hit", function(target: string, damage: number)
  print(target, damage)
end)
return true
