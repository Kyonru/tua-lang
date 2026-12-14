local function options()
  return { args = { title = "Game", amount = 3 } }
end
local function bad()
  return { args = { unsafe = { score = 4 } } }
end
return { options = options, bad = bad }
