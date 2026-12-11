--!strict
local options = {
  maxVoices = 3,
  overflow = "steal",
  buses = { sfx = { parent = "master" } },
  cues = {
    jump = {
      source = love.audio.newSource("jump.wav", "static"),
      bus = "sfx",
      overflow = "reject",
    },
  },
  effects = { cave = { type = "reverb" } },
}
local audio = audioSystem(options)
audio:play("jump", { effect = "cave" })
return audio
