export type Item = { kind: "flat" | "multiply", payload: { score: number } }
export type View = Readonly<{ Item }>
local owned: { Item } = { { kind = "flat", payload = { score = 2 } } }
local function read(): View
  return owned
end
local function change()
  owned[1].payload.score = 4
end
return { read = read, change = change }
