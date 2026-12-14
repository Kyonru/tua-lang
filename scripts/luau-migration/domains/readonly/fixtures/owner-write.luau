local owned = { nested = { name = "Hi" } }
local view: Readonly<typeof(owned)> = owned
local n: string = view.nested.name
owned.nested.name = "updated"
local growth = {}
growth.name = "Hi"
local growthView: Readonly<typeof(growth)> = growth
growth.other = 42
local name: string = growthView.name
local other: number = growthView.other
assert(rawequal(view, owned) and rawequal(view.nested, owned.nested))
assert(n == "Hi" and view.nested.name == "updated")
assert(rawequal(growthView, growth) and name == "Hi" and other == 42)
