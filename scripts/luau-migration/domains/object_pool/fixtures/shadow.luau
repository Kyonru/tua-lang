--!strict
local function objectPool(options)
  return options.create()
end
local item = objectPool({
  create = function()
    return { hp = 1 }
  end,
})
return item.hp
