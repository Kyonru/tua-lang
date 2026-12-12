--!strict
local audio = audioSystem({
  buses = {
    master = { volume = 1 },
    music = { parent = "master" },
    sfx = { parent = "master", maxVoices = 4 },
  },
  effects = { cave = { type = "reverb", volume = 0.5 } },
  cues = {
    jump = { source = love.audio.newSource("jump.wav", "static"), bus = "sfx", effect = "cave" },
  },
  music = {
    combat = {
      analysis = "assets/combat.wav",
      layers = { drums = { source = love.audio.newSource("drums.wav", "stream") } },
    },
  },
})
local voice, status = audio:play("jump", { effect = "cave", fadeIn = 0.05 })
print(status)
if voice then
  voice:fadeTo(0.8, { duration = 0.25, curve = "smoothstep" })
end
audio:setMusicState("combat", { quantize = "bar" })
audio:setMusicLayer("drums", 1)
audio:setBusVolume("sfx", 0.5)
local subscription = audio:on("beat", function(event)
  print(event.beat + 1, event.position, event.state)
end)
audio:once("voiceStarted", function(event)
  event.voice:setVolume(0.5)
end)
audio:subscribe(function(state, previous)
  print(state.activeVoices - previous.activeVoices)
end)
local snapshot = audio:snapshot()
local bus = snapshot.buses.sfx
if bus then
  print(bus.gain + 1)
end
return audio
