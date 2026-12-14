--!strict
local audio = audioSystem({})
local function subscribe(which: "beat" | "bar")
  audio:on(which, function(event)
    local wrong: string = event.position
    print(event.voice)
    print(event.beat + 1)
  end)
end
subscribe("bar")
return audio
