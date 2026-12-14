--!strict
local function stateMachine(options: { current: number })
  return options
end
local machine = stateMachine({ current = 4 })
local current = machine.current
return current
