--!strict
local controls = input({
  controls = {
    left = { "key:nope" },
    confirm = { "button:unknown", "mouse:0", 2 },
  },
  pairs = {
    move = { "left", "right", "up", "down" },
    confirm = { "left", "left", "left" },
  },
  deadzone = -1,
})
controls:get("typo")
controls:pressed("missing")
local x: string = controls:get("left")
return x
