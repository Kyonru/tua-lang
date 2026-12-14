--!strict
local audio = audioSystem({})
local function subscribe(which: "beat" | "bar")
  audio:on(which, function(event)
    print(event.state, event.position)
    if event.beat then
      print(event.beat + 1)
    end
    if event.bar then
      print(event.bar + 1)
    end
  end)
end
subscribe("bar")
return audio
