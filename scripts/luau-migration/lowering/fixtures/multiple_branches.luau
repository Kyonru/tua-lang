-- Luau evaluates elseif predicates in source order and chooses the first match.
local function decide()
  return if false then 0 elseif true then 1 elseif true then 2 else 3
end

assert(decide() == 1, "elseif evaluation order changed")
