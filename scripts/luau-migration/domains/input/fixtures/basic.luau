--!strict
local controls = input({
  controls = {
    left = { "key:left", "axis:leftx-" },
    right = { "key:right", "axis:leftx+" },
    up = { "sc:w" },
    down = { "sc:s" },
    confirm = { "key:return", "button:a", "mouse:1", "hat:1u" },
  },
  pairs = {
    move = { "left", "right", "up", "down" },
  },
  pointer = true,
  deadzone = 0.25,
})
local amount = controls:get("confirm")
local x, y = controls:get("move")
local rawX, rawY = controls:getRaw("move")
local device = controls:getActiveDevice()
local pressed = controls:pressed("confirm")
local pointerX, pointerY = controls:pointer()
controls:update()
local function read(name: "confirm" | "move")
  local x, y = controls:get(name)
  return x, y
end
return amount, x, y, rawX, rawY, device, pressed, pointerX, pointerY, read
