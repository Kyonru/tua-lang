--!strict
stateMachine({})
stateMachine(7)
stateMachine()
stateMachine({ events = {} }, {})
stateMachine({
  initial = 1,
  events = {
    { name = "open", from = true, to = "open" },
    { name = 1, from = "open", to = 2 },
    { name = "close", from = "open" },
    false,
  },
})
