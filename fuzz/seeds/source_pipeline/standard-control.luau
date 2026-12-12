local score = 3
for index = 1, 4 do
  if index == 2 then
    continue
  end
  score += if index > 2 then index else 0
end
local caption = `score {score}`
return caption
