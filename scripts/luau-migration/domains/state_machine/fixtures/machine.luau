--!strict
return stateMachine({
  initial = "idle",
  events = {
    { name = "start", from = "idle", to = "running" },
    { name = "stop", from = "running", to = "idle" },
  },
})
