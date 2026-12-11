--!strict
local bridge = require("./bridge")
local game = bridge.nested.game
local menu = bridge.nested.menu
game:emit("changed", "wrong", 4)
menu:emit("changed", false)
game:on("changed", function(dead, amount)
  local wrong: string = dead
  print(wrong, amount)
end)
menu:on("changed", function(reason)
  local wrong: boolean = reason
  print(wrong)
end)
game:emit("player.hit", { hp = "bad", name = "Ada" }, 4)
return true
