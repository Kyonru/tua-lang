--!strict
local scanner = require("scanner")
local wave = scanner.s.wave
local wrong: number = wave
wave:release()
scanner:update("wrong")
return scanner
