local owned = { nested = { name = "Hi" } }
local view: Readonly<typeof(owned)> = owned
local n: string = view.nested.name
owned.nested.name = 1
view.nested.name = "bad"
