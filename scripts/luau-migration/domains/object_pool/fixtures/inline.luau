--!strict
local pool = objectPool({
  create = function()
    return { hp = 1, label = "x" }
  end,
  reset = function(item)
    item.hp += 1
    local label: string = item.label
    print(label)
  end,
  dispose = function(item)
    print(item.label)
  end,
  initial = 2,
})
local acquired = pool:acquire()
local hp: number = acquired.hp
return hp
