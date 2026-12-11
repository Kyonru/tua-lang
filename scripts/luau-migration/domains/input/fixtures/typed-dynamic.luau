--!strict
local options: InputConfig = {
  controls = {
    confirm = { "key:return" },
  },
}
local controls = input(options)
local amount, y = controls:get("confirm")
return amount, y
