--!strict
local function make(options: AudioSystemOptions)
  local audio = audioSystem(options)
  audio:play("runtimeCue")
  audio:setBusVolume("runtimeBus", 0.5)
  audio:setMusicState("runtimeScene")
  return audio
end
return make
