local function wrapper(key: I18nKey, locale: I18nLocale): I18nTranslation
  return I18n.t(key, nil, locale)
end
return wrapper
