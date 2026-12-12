--!strict
local options = {
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
  callbacks = {
    onbeforeopen = function()
      return false
    end,
  },
}
local dynamic = stateMachine(options)
local current = dynamic.current
local canOpen, destination = dynamic:can("open")
return current, canOpen, destination
