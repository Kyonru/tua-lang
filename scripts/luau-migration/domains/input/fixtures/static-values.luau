--!strict
local source: "key:nope" = "key:nope"
local valid = input({
  controls = {
    confirm = { "mouse:+1", "axis:+1+", "button:17", "hat:9u" },
  },
})
input({
  controls = {
    confirm = { source },
  },
})
return valid
