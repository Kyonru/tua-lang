--!strict
local Runtime = require("tuastatemachine")
local door = Runtime.create({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
})
Runtime.is(door, "wrong")
Runtime.can(door, "missing")
Runtime.transition(door, 1)
Runtime.cancelTransition({}, "open")
