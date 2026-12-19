"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { parse } = require("jsonc-parser");
const { spellingConfig, addImport, localesFrom } = require("../../src/dialogue/spellcheck");
const { dialogueSetupHtml } = require("../../src/dialogue/setup-presentation");

const values = {
  source: "src",
  i18n: { catalogs: [{ locale: "fr", path: "locales/fr.lua" }] },
};
function regex(pattern) {
  const last = pattern.lastIndexOf("/");
  return new RegExp(pattern.slice(1, last), pattern.slice(last + 1));
}

test("dialogue spelling covers prose, choices and reasons, excluding dialogue syntax", () => {
  const config = spellingConfig(values, "en, fr, en");
  assert.equal(config.enabledFileTypes.tdialogue, true);
  const settings = config.languageSettings[0];
  assert.equal(settings.language, "en,fr");
  const source = [
    "@dialogue 1", "@characters Cast \"characters\"", "[start]", "// @id unique",
    "Cast.Guide: Hello %{playerName}! [style=whisper]Welcome[/style] (end)",
    "-> Continue [target:next]", "@enabled context.isReady", "@reason Try again.",
  ].join("\n");
  const prose = source.match(regex(settings.includeRegExpList[0])).map(line => {
    for (const pattern of settings.ignoreRegExpList) line = line.replace(regex(pattern), "");
    return line.trim();
  });
  assert.deepEqual(prose, ["Hello ! Welcome", "Continue", "Try again."]);
  const catalog = config.overrides[0];
  assert.equal(catalog.filename, "src/locales/fr.lua");
  assert.equal(catalog.language, "fr");
  assert.deepEqual('return { fr = { hello = "Bonjour", bye = [=[Au revoir]=] } }'.match(regex(catalog.includeRegExpList[0])), ['"Bonjour"', "[=[Au revoir]=]"]);
  assert.equal(spellingConfig(values, "fr").languageSettings[0].language, "fr");
  assert.throws(() => localesFrom(""), /locales/);
  const scoped = spellingConfig(values, "es", "tua-dialogue-words-project");
  assert.equal(scoped.languageSettings[0].language, undefined);
  assert.equal(scoped.languageSettings[0].dictionaries, undefined);
  assert.equal(scoped.overrides[0].filename, "src/**/*.tdialogue");
  assert.equal(scoped.overrides[0].language, "es");
  assert.deepEqual(scoped.overrides[0].dictionaries, ["tua-dialogue-words-project"]);
});

test("CSpell imports preserve JSONC comments, words and custom dictionaries", () => {
  const before = '{\n  // Shared team vocabulary\n  "words": ["harborfolk"],\n  "import": ["./shared.json"],\n  "dictionaryDefinitions": [{"name":"story", "path":"words.txt"}],\n}';
  const imported = addImport(before, ".vscode/tua-dialogue.cspell.json");
  assert.match(imported, /Shared team vocabulary/);
  assert.deepEqual(parse(imported).words, ["harborfolk"]);
  assert.deepEqual(parse(imported).dictionaryDefinitions, [{ name: "story", path: "words.txt" }]);
  assert.deepEqual(parse(imported).import, ["./shared.json", ".vscode/tua-dialogue.cspell.json"]);
  assert.equal(addImport(imported, ".vscode/tua-dialogue.cspell.json"), imported);
  const settings = '{ "cSpell.import": ["/old/project/.vscode/tua-dialogue.cspell.json", "./shared.json"] }';
  assert.deepEqual(parse(addImport(settings, "${workspaceFolder}/.vscode/tua-dialogue.cspell.json",
    "cSpell.import", "/old/project/.vscode/tua-dialogue.cspell.json"))["cSpell.import"],
  ["./shared.json", "${workspaceFolder}/.vscode/tua-dialogue.cspell.json"]);
  assert.throws(() => addImport("{invalid", "new.json"), /Repair/);
});

test("setup presents configuration, optional writing tools and explicit apply", () => {
  const html = dialogueSetupHtml({ cspSource: "test" });
  for (const label of ["Project sources", "New dialogue defaults", "Localization", "Preview and export", "Writing tools", "Apply project settings", "Preview changes"]) {
    assert(html.includes(label), label);
  }
  assert.match(html, /Content-Security-Policy/);
  assert.match(html, /aria-live="polite"/);
});
