--!strict
local Library = require("schema")
local Profile = Save.contract({
  slot = "profile",
  version = 3,
  schema = Library.Schema,
  migration_schemas = { [1] = Library.Previous, [2] = Library.Previous },
  migrations = {
    [1] = Library.migrate,
    [2] = function(old)
      return { score = old.points + 1, mode = "waiting" }
    end,
  },
})
return Profile:defaults().score
