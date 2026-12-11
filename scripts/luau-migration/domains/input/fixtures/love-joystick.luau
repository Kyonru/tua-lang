--!strict
local joysticks = love.joystick.getJoysticks()
local controls = input({
  controls = {
    confirm = { "button:a", "axis:leftx+" },
  },
  joystick = joysticks[1],
})
local amount = controls:get("confirm")
return amount
