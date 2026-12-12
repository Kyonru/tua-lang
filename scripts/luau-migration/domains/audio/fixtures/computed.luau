--!strict
local options = {
  buses = { sfx = { volume = 1 } },
  cues = { jump = { source = love.audio.newSource("jump.wav", "static") } },
}
local audio = audioSystem(options)
audio:play("jump")
audio:play("wrong")
audio:setBusVolume("sfx", 0.5)
audio:setBusVolume("wrong", 0.5)
return audio
