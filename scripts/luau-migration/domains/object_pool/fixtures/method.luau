--!strict
local factory = {}
function factory.make()
  return { hp = 1, label = "x", equipped = false }
end
local makePool = objectPool
local pool = makePool({
  reset = function(item)
    item.hp += 1
    local label: string = item.label
    item.equipped = true
    print(label)
  end,
  create = function()
    return factory.make()
  end,
  dispose = function(item)
    local active: boolean = item.equipped
    print(active)
  end,
})
local item = pool:acquire()
local hp: number = item.hp
return item
