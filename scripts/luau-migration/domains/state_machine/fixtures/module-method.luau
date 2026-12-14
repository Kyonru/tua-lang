--!strict
local Runtime = require("tuastatemachine")
local door = Runtime.create({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
})
local result = Runtime.is(door, "closed")
local canOpen, destination = Runtime.can(door, "open")
return result, canOpen, destination
