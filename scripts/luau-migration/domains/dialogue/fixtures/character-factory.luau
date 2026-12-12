return {
  Guide = {
    name = "Guide",
    portrait = "guide.png",
    expressions = {
      happy = { portrait = "guide-happy.png" },
    },
    speech = Dialogue.speechProfile({
      sampleSet = "guide",
      pitchMin = 0.8,
      pitchMax = 1.1,
      variation = 0.5,
      gain = 0.4,
      minCueInterval = 0.1,
      cadence = "character",
    }),
  },
}
