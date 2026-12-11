type Character = {
  name: string,
  portrait: string,
  expressions: { happy: { portrait: number } },
  speech: DialogueSpeechProfile?,
}
local guide: Character = {
  name = "Guide",
  portrait = "guide.png",
  expressions = { happy = { portrait = 5 } },
  speech = Dialogue.speechProfile({
    sampleSet = "guide",
    pitchMin = 0.8,
    pitchMax = 1.1,
    variation = 0.5,
    gain = 0.4,
    minCueInterval = 0.1,
    cadence = "character",
  }),
}
return { Guide = guide }
