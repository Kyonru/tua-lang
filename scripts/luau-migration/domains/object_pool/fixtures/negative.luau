--!strict
local pool = objectPool({
  create = function()
    return { hp = 1, label = "x" }
  end,
  reset = function(item)
    item.hp = "wrong"
    print(item.missing)
  end,
  dispose = function(item)
    local value: boolean = item.label
    print(value)
  end,
})
local acquired = pool:acquire()
local wrong: string = acquired.hp
return acquired
