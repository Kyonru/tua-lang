local imported = require("translate")
local good = imported("menu.greeting", "fr-CA")
local bad = imported("menu.nope", "zz")
local function direct(key: I18nKey)
  return key
end
local bad2 = direct("missing")

do
  type I18nKey = string
  local function shadow(key: I18nKey)
    return key
  end
  local unrelated = shadow("not-catalog")
end

return bad, bad2, good
