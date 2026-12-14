package.path = "./?.lua;./?/init.lua;" .. package.path
local Feel = require("lib.feel")
assert(Feel == require("lib.feel"))

Feel.define("pulse", { duration = 0.5, strength = 2 })
assert(Feel.play("pulse"))
assert(Feel.amount("pulse") == 2)
Feel.update(0.25)
assert(Feel.amount("pulse") == 1)
Feel.update(0.25)
assert(Feel.amount("pulse") == 0)
assert(not Feel.play("absent"))

print("unchanged LuaCATS-backed runtime passed")
