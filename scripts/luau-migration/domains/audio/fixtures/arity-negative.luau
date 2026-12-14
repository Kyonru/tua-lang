--!strict
audioSystem(4)
audioSystem(nil)
audioSystem()
audioSystem({}, {})
local audio = audioSystem({})
audio:on("beat")
audio:on("beat", 4)
audio:on("beat", function(event: number)
  print(event)
end)
return audio
