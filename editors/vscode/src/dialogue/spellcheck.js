"use strict";

const path = require("node:path");
const { parse, modify, applyEdits } = require("jsonc-parser");

const SPELL_CHECKER = "streetsidesoftware.code-spell-checker";
const DICTIONARIES = [
  "ancient-greek", "arabic", "armenian", "australian-english", "austrian-german",
  "azerbaijani", "basque", "belarusian", "bengali", "british-english", "british-english-ise",
  "bulgarian", "canadian-english", "catalan", "croatian", "czech", "danish", "dutch",
  "esperanto", "estonian", "finnish", "french", "french-reforme", "galician", "german",
  "greek", "hebrew", "hungarian", "indonesian", "italian", "latin", "latvian",
  "lithuanian", "macedonian", "mongolian", "norwegian-bokmal", "norwegian-nynorsk",
  "persian", "polish", "portuguese", "portuguese-brazilian", "romanian", "russian",
  "scottish-gaelic", "serbian", "slovak", "slovenian", "spanish", "swedish",
  "swiss-german", "thai", "turkish", "ukrainian", "vietnamese",
];

const PROSE = String.raw`/^[ \t]*(?:->\s*|@reason\s+|(?:[\p{L}\p{N}_.-]+)?\s*:\s*).*$/gmu`;
const SYNTAX = [
  String.raw`/^[ \t]*(?:->\s*|@reason\s+|(?:[\p{L}\p{N}_.-]+)?\s*:\s*)/gmu`,
  String.raw`/\[target:[^\]\n]*\]|\(end\)\s*$/gm`,
  String.raw`/%{1,2}\{[^}\n]*\}|\\./g`,
  String.raw`/\[\/?(?:em|thought|underline|strike|highlight|whisper|style|pronounce|pause|speed|color|size)(?:[= ][^\]\n]*)?\]/g`,
];
const TRANSLATION = String.raw`/(?<==\s*)(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\[(=*)\[[\s\S]*?\]\1\])/g`;

function localesFrom(value) {
  const locales = [...new Set(value.split(",").map(part => part.trim()).filter(Boolean))];
  if (!locales.length || locales.some(locale => !/^[a-z]{2,8}(?:[-_][a-z0-9]{2,8})*$/i.test(locale))) {
    throw new Error("Enter comma-separated dictionary locales, such as en, fr, pt-BR.");
  }
  return locales.join(",");
}

function spellingConfig(values, locales, scopedDictionary) {
  const language = localesFrom(locales);
  const dictionary = scopedDictionary || "tua-dialogue-words";
  const source = values.source.replaceAll("\\", "/");
  const dialogue = {
    language,
    dictionaries: [dictionary],
    includeRegExpList: [PROSE],
    ignoreRegExpList: SYNTAX,
  };
  return {
    version: "0.2",
    // CSpell treats .vscode and .config as project configuration directories.
    // Version 0.2 uses their owning project as the default glob root.
    enabledFileTypes: { tdialogue: true },
    dictionaryDefinitions: [{ name: dictionary, path: "./tua-dialogue-words.txt", addWords: true }],
    languageSettings: [{
      languageId: "tdialogue",
      ...(scopedDictionary ? { includeRegExpList: [PROSE], ignoreRegExpList: SYNTAX } : dialogue),
    }],
    overrides: [...(scopedDictionary ? [{ filename: path.posix.join(source, "**/*.tdialogue"), ...dialogue }] : []), ...values.i18n.catalogs.map(catalog => ({
      filename: path.posix.join(source, catalog.path.replaceAll("\\", "/")),
      language: catalog.locale,
      dictionaries: [dictionary],
      includeRegExpList: [TRANSLATION],
      ignoreRegExpList: [...SYNTAX.slice(2), String.raw`/^[ \t]*--.*$/gm`],
    }))],
  };
}

function addImport(source, relative, key = "import", replacedPath) {
  const errors = [];
  const config = parse(source, errors, { allowTrailingComma: true });
  if (errors.length || !config || typeof config !== "object" || Array.isArray(config)) {
    throw new Error("Repair the existing CSpell configuration before adding the dialogue import.");
  }
  const imports = typeof config[key] === "string" ? [config[key]] : config[key] || [];
  if (!Array.isArray(imports) || imports.some(item => typeof item !== "string")) {
    throw new Error("CSpell imports must contain configuration paths.");
  }
  const next = [...new Set([...imports.filter(item => item !== replacedPath), relative])];
  if (JSON.stringify(next) === JSON.stringify(imports)) return source;
  return applyEdits(source, modify(source, [key], next, {
    formattingOptions: { insertSpaces: true, tabSize: 2 },
  }));
}

module.exports = { SPELL_CHECKER, DICTIONARIES, spellingConfig, localesFrom, addImport };
