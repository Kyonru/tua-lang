-- A comment attached to an erased type.
type Choice = boolean | nil

-- The runtime declarations below should retain comments, including é.
local score: number = 0
local order: { string } = {}
local entries = { { value = 1 }, { value = 2 } }

local function receiver()
  table.insert(order, "receiver")
  return entries
end

local function key()
  table.insert(order, "key")
  return 1
end

local function rhs()
  table.insert(order, "rhs")
  return 4
end

receiver()[key()].value += rhs() -- single evaluation
assert(table.concat(order, ",") == "receiver,key,rhs")
assert(entries[1].value == 5)
assert(entries[2].value == 2)

for i = 1, 5 do
  if i % 2 == 0 then
    continue
  end
  score += i
end
assert(score == 9)

local function choice(condition: boolean): Choice
  return if condition then false else nil
end
assert(choice(true) == false)
assert(choice(false) == nil)

local output = `score {score}: \{literal\} 100%`
assert(output == "score 9: {literal} 100%")
assert(0b11 + 1_000 == 1003)
assert(-7 // 3 == -3)

local function multi(): (number, number)
  return 3, 4
end

local first, second = multi()
assert(first == 3 and second == 4)

local only, noSecond = multi() :: number
assert(only == 3 and noSecond == nil)

print("conformance passed")
