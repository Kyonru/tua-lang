local Factory = require("generic-wrapper-factory")
local owned = { nested = { name = "game" } }
local view = Factory.forward(Factory.borrow(owned))
view.nested.name = "bad"
local escape: typeof(owned) = view
