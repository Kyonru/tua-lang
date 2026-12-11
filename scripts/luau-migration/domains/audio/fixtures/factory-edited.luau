--!strict
return audioSystem({
  buses = { ambience = { volume = 0.8 } },
  effects = { room = { type = "reverb" } },
  cues = {
    dash = {
      source = love.audio.newSource("dash.wav", "static"),
      bus = "ambience",
      effect = "room",
    },
  },
  music = {
    exploration = {
      layers = { strings = { source = love.audio.newSource("strings.wav", "stream") } },
    },
  },
})
