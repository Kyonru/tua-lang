--!strict
local function audioSystem(_options: {})
  return {
    play = function(self, value: number)
      return value + 1
    end,
  }
end
local audio = audioSystem({})
local result: number = audio:play(3)
return result
