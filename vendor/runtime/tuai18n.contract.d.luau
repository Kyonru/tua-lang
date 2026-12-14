-- Trusted ordinary signatures for vendor/runtime/tuai18n.lua.
-- Catalog-derived return and literal contracts attach to these resolved
-- function types; a computed key remains open to ordinary strings.
export type I18nKey = string
export type I18nLocale = string
export type I18nLines = { string }
export type I18nTranslation = string | I18nLines | nil
export type I18nArgs = { [string]: unknown }
export type I18nDialogueArgs = { [string]: string | number | boolean }
export type I18nDialogueTemplate = { template: string, locale: string?, variant: string? }
export type I18nDate = {
  year: number,
  month: number,
  day: number,
  hour: number,
  min: number,
  sec: number,
  wday: number,
  yday: number,
  isdst: boolean,
}
export type I18nRuntime = {
  t: (key: I18nKey, args: I18nArgs?, locale: I18nLocale?) -> I18nTranslation,
  setLocale: (locale: I18nLocale) -> (),
  getLocale: () -> I18nLocale,
  getLocales: () -> { I18nLocale },
  dialogue: (key: I18nKey, source: string, args: I18nDialogueArgs, locale: I18nLocale) -> string,
  dialogueTemplate: (key: I18nKey, source: string, args: I18nDialogueArgs, locale: I18nLocale) -> I18nDialogueTemplate,
  formatNumber: (number: number) -> string,
  formatPrice: (amount: number) -> string,
  formatDate: (pattern: string?, date: I18nDate?) -> string,
}
declare I18n: I18nRuntime
