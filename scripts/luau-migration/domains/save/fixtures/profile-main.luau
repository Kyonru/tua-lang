--!strict
local Profile = require("schema")
local game = store({ profile = Profile:defaults(), temp = 0 })
local binding = Profile:bind(game, {
  select = function(state)
    state.temp += 1
    return state.profile
  end,
})
local data, issue = Profile:load()
if data then
  print(data.mode, data.score, data.note)
end
local ok, writeError = Profile:save({ score = 1, mode = "ready", entries = {} })
return binding, ok, issue, writeError
