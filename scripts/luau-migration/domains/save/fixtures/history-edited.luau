local Schema =
  Save.record({ score = Save.number(0), mode = Save.enum({ "ready", "waiting" }, "ready") })
local Previous = Save.record({ points = Save.string("0") })
local function namedMigration(old: { points: number }): { score: number, mode: "ready" | "waiting" }
  return { score = old.points, mode = "ready" }
end
return { Schema = Schema, Previous = Previous, migrate = namedMigration }
