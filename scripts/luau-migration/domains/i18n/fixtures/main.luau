local imported = require("translate")
local ordinary = require("ordinary")
local greeting: string = imported
local number: number = ordinary.n
local name = "Ada"
local args = { name = name, score = 2 }
local localGreeting: string = I18n.t("menu.greeting", args)
local lines = I18n.t("menu.lines")
local first: string = lines[1]
local coins: string = I18n.t("hud.coins", { count = 3 })
local function dynamic(key: I18nKey): I18nTranslation
  return I18n.t(key)
end
local mixed: I18nTranslation = I18n.t("menu.mixed")
local computed: I18nTranslation = I18n.t("menu.computed")
I18n.setLocale("fr-CA")

do
  local I18n = { t = function(key: string)
    return key
  end }
  local fake: string = I18n.t("fake")
end
return greeting
