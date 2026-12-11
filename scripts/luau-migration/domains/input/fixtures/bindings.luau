--!strict
local Baton = require("baton")
return Baton.new({
  controls = {
    left = { "key:a" },
    right = { "key:d" },
    up = { "key:w" },
    down = { "key:s" },
    action = { "key:space" },
  },
  pairs = {
    move = { "left", "right", "up", "down" },
  },
})
