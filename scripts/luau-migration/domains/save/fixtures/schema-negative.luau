--!strict
local required = Save.record({ count = Save.number() })
Save.shape(required)
Save.array(Save.optional(Save.string()), {})
Save.enum({ "ready", "ready" }, "invalid")
Save.record({ bad = 3 })
Save.array(Save.number(), { 1, "bad" })
Save.shape(Save.number(0))
return required
