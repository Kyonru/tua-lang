--!strict
local Runtime = require("tuastatemachine")
local door = Runtime.create({
  initial = "closed",
  events = {
    { name = "open", from = "closed", to = "open" },
  },
  callbacks = {
    onbeforeopen = function(self, event, from, to)
      if from == "closed" then
        return false
      end
    end,
    onenteropen = function(self, event, from, to)
      if to == "open" then
        return "async"
      end
    end,
  },
})
return door:open()
