-- Comment before an erased declaration.
type Choice = -- Comment on erased syntax.
  boolean | nil

local count: number = 0
count += -- Comment in retained compound assignment.
  1

local label = `count {count}`
return label
