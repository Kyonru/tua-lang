--!strict
local load = love.audio.newSource
local gain = 0.7
local function sound(path: string): Source
  return load(path, "static")
end
local config = {
  buses = {
    ["UI:🎵"] = { volume = gain, muted = false },
    music = { parent = "master", volume = 1 },
  },
  cues = {
    jump = {
      source = load("assets/jump.wav", "static"),
      bus = "UI:🎵",
      fadeIn = { duration = 0.25, curve = "smoothstep" },
    },
    localSource = { source = sound("assets/computed.wav"), volume = 0.5 },
  },
  effects = { cave = { type = "reverb" } },
  music = {
    battle = {
      bpm = 120,
      signature = { 4, 4 },
      layers = { drums = { source = load("assets/drums.wav", "stream"), volume = 0 } },
    },
  },
}
local audio = audioSystem(config)
do
  local function audioSystem(options: {})
    return options
  end
  audioSystem({ cues = { fake = { source = load("fake.wav", "static") } } })
end
return audio
