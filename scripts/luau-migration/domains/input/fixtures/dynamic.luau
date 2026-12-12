--!strict
local config = {
  controls = {
    confirm = { "key:return" },
  },
}
local controls = input(config)
local amount, y = controls:get("confirm")
return amount, y, controls.config.deadzone
