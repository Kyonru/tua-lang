--!strict
local machine = stateMachine({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
  callbacks = {
    onbeforeopen = function(self, event)
      print(self.current, event)
      return false, "ignored"
    end,
  },
})
return machine:open()
