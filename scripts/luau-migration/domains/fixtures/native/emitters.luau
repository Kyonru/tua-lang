--!strict
local bridge = require("./bridge")
local gameEvents = bridge.nested.game
local menuEvents = bridge.nested.menu
gameEvents:emit("changed", true, 4)
menuEvents:emit("changed", "pause")
return true
