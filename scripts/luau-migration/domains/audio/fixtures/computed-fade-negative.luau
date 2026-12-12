--!strict
local options = {
  cues = {
    jump = {
      source = love.audio.newSource("jump.wav", "static"),
      fadeIn = { duration = 0.25, curve = "wrong" },
    },
  },
}
return audioSystem(options)
