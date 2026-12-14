--!strict
local door = stateMachine({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
    { name = "close", from = "open", to = "closed" },
    { name = "current", from = "*", to = "closed" },
  },
  callbacks = {
    onenterbad = function(self, event)
      self:missing()
      self:transition("unknown")
      return event + 1
    end,
    onbeforeopen = function(self, event: number)
      return "wrong"
    end,
  },
})
door:unknown()
door:is("missing")
door:can("unknown")
door.current = "wrong"
return door
