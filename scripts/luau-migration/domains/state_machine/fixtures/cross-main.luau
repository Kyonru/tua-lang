--!strict
local machine = require("machine")
local current = machine.current
local canOpen, destination = machine:can("start")
machine:start()
return current, canOpen, destination
