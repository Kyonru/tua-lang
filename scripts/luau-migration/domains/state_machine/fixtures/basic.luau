--!strict
local makeMachine = stateMachine
local door = makeMachine({
  callbacks = {
    onbeforeopen = function(self, event, from, to, actor)
      local current = self.current
      local can, destination = self:can(event)
      print(current, from, to, destination, can)
      return actor ~= nil
    end,
    onenteropen = function(self, event)
      self:transition(event)
      return self.ASYNC
    end,
    onstatechange = function(self, event, from, to)
      print(self.current, event, from, to)
    end,
  },
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
    { name = "close", from = { "open", "locked" }, to = "closed" },
    { name = "lock", from = "*", to = "locked" },
  },
})
local current = door.current
local canOpen, destination = door:can("open")
door:open({ name = "Mina" })
door:close()
door:lock()
return current, canOpen, destination
