--!strict
local Runtime = require("tuastatemachine")
local door = Runtime.create({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
  callbacks = {
    onbeforeopen = function(
      self: StateMachine,
      event: "open",
      from: "closed" | "open",
      to: "closed" | "open"
    )
      print(self.current, event, from, to)
      return "async"
    end,
    onenteropen = function(self, event)
      print(self.current, event)
      return "async"
    end,
  },
})
local current = door.current
door:open()
return current, Runtime.ASYNC
