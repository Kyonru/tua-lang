--!strict
return audioSystem({
  buses = { sfx = { volume = 0.8 } },
  effects = { cave = { type = "reverb" } },
  cues = {
    jump = { source = love.audio.newSource("jump.wav", "static"), bus = "sfx", effect = "cave" },
  },
  music = {
    combat = { layers = { drums = { source = love.audio.newSource("drums.wav", "stream") } } },
  },
})
