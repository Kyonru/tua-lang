--!strict
local a = objectPool({
  create = function()
    return { hp = 1 }
  end,
  reset = false,
})
local b = objectPool({
  create = function()
    return { hp = 2 }
  end,
  dispose = 4,
})
local c = objectPool({
  create = function()
    return { hp = 3 }
  end,
  initial = "x",
})
local d = objectPool({ create = false })
local e = objectPool({
  create = function(required: number)
    return { hp = required }
  end,
})
local f = objectPool({})
return { a, b, c, d, e, f }
