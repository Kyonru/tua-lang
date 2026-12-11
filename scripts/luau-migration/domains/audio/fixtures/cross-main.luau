--!strict
local audio = require("factory")
local voice, status = audio:play("jump", { effect = "cave" })
audio:setBusVolume("sfx", 0.7)
audio:setMusicState("combat")
audio:setMusicLayer("drums", 0.5)
audio:on("voiceStarted", function(event)
  event.voice:setPitch(1)
end)
return audio
