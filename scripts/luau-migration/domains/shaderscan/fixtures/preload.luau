--!strict
local scanner = ShaderScan.new()
local entries = { { name = "wave", path = "assets/wave.glsl" } }
local job = scanner:preload(entries, function(state)
  print(state.completed + 1)
  local done: boolean = state.done
  if state.current_path then
    print(state.current_path .. "!")
  end
end, function(state)
  print(state.failed + 1)
  state:cancel()
end)
local total: number = job.total
return scanner
