-- Copy the erased declaration at its type-only use site; neither the
-- declaration file nor the side-effecting module becomes a runtime require.
type Payload = { label: string }
type Result = { count: number }

local payload: Payload = { label = "draft" }
local result: Result = { count = 2 }
assert(package.loaded.contracts == nil)
assert(package.loaded.effects == nil)
print(payload.label, result.count)

local value = require("effects")
assert(value == require("effects"))
assert(value.count == 1)
assert(package.loaded.contracts == nil)
print("type import absence passed")
