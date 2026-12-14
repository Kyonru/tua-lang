type Item = { value: number }
local source: Item = { value = 1 }
local view: Readonly<Item> = source
view = source
view.value = 2
local owner: { item: Readonly<Item> } = { item = source }
owner = { item = source }
owner.item.value = 3
owner.item = source
owner.item.value = 4
