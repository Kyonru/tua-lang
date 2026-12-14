local Factory = require("generic-wrapper-factory")
local owned = { nested = { name = "game" } }
local view = Factory.forward(Factory.borrow(owned))
local name: string = view.nested.name
owned.nested.name = "normal"
assert(rawequal(view, owned) and name == "game" and view.nested.name == "normal")
