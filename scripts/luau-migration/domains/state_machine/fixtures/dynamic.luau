--!strict
local function config(initial: string): StateMachineOptions
  return { initial = initial, events = { { name = "start", from = initial, to = "running" } } }
end
local dynamic = stateMachine(config("idle"))
local current = dynamic.current
local canOpen, destination = dynamic:can("start")
return current, canOpen, destination
