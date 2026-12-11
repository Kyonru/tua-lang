--!strict
local scanner = require("scanner")
local collection = scanner.s
local wave = collection.wave
local nullable: Shader? = wave
if wave then
  print(wave:hasUniform("time"))
  ShaderScan.safe_send(wave, "optional", 1)
  scanner:safe_send("wave", "optional", 1)
end
local direct = scanner:load_shader("wave", "assets/wave.glsl")
local loaded: Shader = direct
return nullable
