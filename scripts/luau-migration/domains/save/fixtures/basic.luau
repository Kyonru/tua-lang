--!strict
local Schema = require("schema")
local shape = Save.shape(Schema)
local record = shape.copy({ score = 3, mode = "ready", entries = { { id = "x", count = 1 } } })
local profile = Save.contract({ slot = "profile", version = 2, schema = Schema })
local defaults = profile:defaults()
local score: number = record.score + defaults.score
local mode = record.mode
local note = defaults.note
local loaded, issue = profile:load()
if loaded then
  print(loaded.entries[1].id, loaded.entries[1].count)
end
if issue then
  print(issue.code)
end
local ok, writeIssue = profile:save(record)
return score, mode, note, ok, writeIssue
