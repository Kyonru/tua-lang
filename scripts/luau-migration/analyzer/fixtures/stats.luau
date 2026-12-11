--!strict
export type Record = { score: number }
local function make(): Record
  return { score = 7 }
end
return { make = make }
