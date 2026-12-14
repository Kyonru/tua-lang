--!strict
local Baton = require("baton")
return Baton.new({
  controls = {
    move = { "key:w" },
    confirm = { "key:return" },
  },
})
