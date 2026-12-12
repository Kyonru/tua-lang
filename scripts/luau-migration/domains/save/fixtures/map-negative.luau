--!strict
local Schema = Save.record({ score = Save.number(0) })
local Profile = Save.contract({
  slot = "name",
  version = 2,
  schema = Schema,
  migrations = 42,
  migration_schemas = { [1] = true },
})
local function badHistory(old)
  return { score = old.points }
end
local wrong = Save.contract({
  slot = "name",
  version = 2,
  schema = Schema,
  migrations = {
    [1] = function(old)
      return { score = old.points }
    end,
  },
  migration_schemas = { [1] = true },
})
return Profile, wrong, badHistory
