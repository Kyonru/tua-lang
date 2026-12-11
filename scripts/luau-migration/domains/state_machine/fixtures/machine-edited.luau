--!strict
return stateMachine({
  initial = "idle",
  events = {
    { name = "begin", from = "idle", to = "playing" },
    { name = "stop", from = "playing", to = "idle" },
  },
})
