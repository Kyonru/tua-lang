--!strict
local p = objectPool({
  create = function()
    return { hp = 1 }
  end,
})
local item = p:acquire()
local hp: number = item.hp
return hp
