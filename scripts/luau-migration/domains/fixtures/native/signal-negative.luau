--!strict
local bridge = require("./bridge")
local game = bridge.nested.game
game:emit("player.hit", { hp = "bad", name = "Ada" }, 4)
game:on("changed", function(dead, amount)
  local wrong: string = dead
  print(wrong, amount)
end)
return true
