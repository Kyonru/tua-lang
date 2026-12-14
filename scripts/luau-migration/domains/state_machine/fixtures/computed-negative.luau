--!strict
local callbacks = { onbeforeopen = 1 }
local options = {
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
  callbacks = callbacks,
}
stateMachine(options)
stateMachine({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
  callbacks = { onbeforeopen = 1 },
})
