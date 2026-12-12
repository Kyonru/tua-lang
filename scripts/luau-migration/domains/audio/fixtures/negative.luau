--!strict
local audio = audioSystem({
  maxVoices = 0,
  buses = { a = { parent = "b" }, b = { parent = "a" } },
  cues = {
    jump = {
      source = love.audio.newSource("jump.wav", "static"),
      bus = "unknown",
      effect = "unknown",
    },
    nope = { source = 42, maxVoices = 0.5, overflow = "wrong" },
  },
  effects = { cave = { type = "reverb" } },
})
audio:play("notConfigured")
audio:play("jump", { effect = "notConfigured" })
audio:setBusVolume("notConfigured", 0.5)
audio:on("notEvent", function(event) end)
audio:on("beat", function(event)
  local wrong: string = event.beat
  print(event.missing)
end)
return audio
