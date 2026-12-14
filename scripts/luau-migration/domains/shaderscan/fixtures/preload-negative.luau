--!strict
local scanner = ShaderScan.new()
local job = scanner:preload({ { name = "wave", path = "assets/wave.glsl" } }, function(state)
  local wrong: string = state.completed
  print(state.missing)
end, function(state)
  local wrong: number = state.cancelled
end)
return job
