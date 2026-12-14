--!strict
local game = store({
  score = 0,
  paused = false,
  playerName = "Ada",
})
local initialScore = game:get().score

return {
  nested = { game = game },
  initialScore = initialScore,
}
