--!strict
local controls = require("bindings")
local x, y = controls:get("move")
local amount = controls:get("action")
local requiredY: number = y
return x, y, amount, requiredY
