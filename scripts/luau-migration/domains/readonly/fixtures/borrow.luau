type A = { x: number, nested: { string } }
type B = { read x: number, read nested: Readonly<{ string }>, read optional: number? }
local owned: A = { x = 1, nested = { "A" } }
local view: Readonly<B> = owned
local function accept(values: Readonly<{ [string]: { name: string, flag: boolean? } }>)
  print(values["a"].name)
end
local inf = { a = { name = "A" }, b = { name = "B", flag = true } }
accept(inf)
