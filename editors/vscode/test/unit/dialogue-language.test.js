"use strict";

const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const oniguruma = require("vscode-oniguruma");
const textmate = require("vscode-textmate");
const manifest = require("../../package.json");
const { DOCUMENT_SELECTOR } = require("../../src/constants");

test("dialogue scripts register their own language and reach the language server", () => {
  assert(manifest.activationEvents.includes("onLanguage:tdialogue"));
  const language = manifest.contributes.languages.find((entry) => entry.id === "tdialogue");
  assert.deepEqual(language.extensions, [".tdialogue"]);
  assert(DOCUMENT_SELECTOR.some((entry) => entry.language === "tdialogue"));
  assert(DOCUMENT_SELECTOR.some((entry) => entry.pattern === "**/*.tdialogue"));
  const contribution = manifest.contributes.snippets.find(entry => entry.language === "tdialogue");
  const snippets = JSON.parse(fs.readFileSync(path.join(__dirname, "../..", contribution.path), "utf8"));
  assert(Object.values(snippets).some(snippet => snippet.prefix === "dialogue-start"));
  assert(Object.values(snippets).every(snippet => snippet.prefix.startsWith("dialogue-") && snippet.body.length > 0));
});

test("dialogue grammar highlights imports and speakers without highlighting prose as code", async () => {
  const wasm = fs.readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm"));
  await oniguruma.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
  const grammarPath = path.join(__dirname, "../../syntaxes/tdialogue.tmLanguage.json");
  const registry = new textmate.Registry({
    onigLib: Promise.resolve({
      createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
      createOnigString: (text) => new oniguruma.OnigString(text),
    }),
    loadGrammar: async () => textmate.parseRawGrammar(fs.readFileSync(grammarPath, "utf8"), grammarPath),
  });
  const grammar = await registry.loadGrammar("text.tdialogue");
  const directive = grammar.tokenizeLine('@characters Cast "characters"', textmate.INITIAL);
  assert(directive.tokens.some((token) => token.scopes.includes("keyword.control.tdialogue")));
  assert(directive.tokens.some((token) => token.scopes.includes("string.quoted.double.tdialogue")));
  const line = "Cast.Guide: local function Hello (end)";
  const tokens = grammar.tokenizeLine(line, directive.ruleStack).tokens;
  assert(tokens[0].scopes.includes("variable.other.tdialogue"));
  const prose = tokens.find((token) => token.startIndex <= line.indexOf("local") && token.endIndex > line.indexOf("local"));
  assert.deepEqual(prose.scopes, ["text.tdialogue", "meta.utterance.tdialogue"]);
  for (const line of ['@event shown 0.2 portrait.pulse', '@timing hold 3 fade 0.35', '@context \"story\"', '@bind name context.player.name', '@branch context.ready [target:yes] [else:no]', '@visible context.ready', '@enabled context.coins >= 20', '@reason Requires coins', '@fallback closed', '@entry external']) {
    const tokens = grammar.tokenizeLine(line, textmate.INITIAL).tokens;
    assert(tokens.some((token) => token.scopes.includes("keyword.control.tdialogue")));
  }
  const condition = grammar.tokenizeLine('@visible not context.hidden and context.coins >= 2 or false', textmate.INITIAL).tokens;
  assert(condition.some((token) => token.scopes.includes("keyword.operator.logical.tdialogue")));
  assert(condition.some((token) => token.scopes.includes("constant.language.tdialogue")));
  const identified = grammar.tokenizeLine('@event shown 0 pulse [id:arrival.pulse] "soft"', textmate.INITIAL).tokens;
  assert(identified.some((token) => token.scopes.includes("entity.name.tag.tdialogue")));
  for (const line of ['@events "story.events"', '@emit shown 0 reward [id:reward.one] {"coins":10}']) {
    const tokens = grammar.tokenizeLine(line, textmate.INITIAL).tokens;
    assert(tokens.some((token) => token.scopes.includes("keyword.control.tdialogue")));
  }
  const scopesAt = (text, fragment, state = textmate.INITIAL, offset = 0) => {
    const index = text.indexOf(fragment, offset);
    assert.notEqual(index, -1, fragment);
    return grammar.tokenizeLine(text, state).tokens
      .find(token => token.startIndex <= index && token.endIndex > index).scopes;
  };
  const expectScope = (text, fragment, scope, state) =>
    assert(scopesAt(text, fragment, state).includes(scope + ".tdialogue"), `${fragment} should use ${scope}`);
  expectScope("[harbor.start]", "harbor.start", "entity.name.label");
  expectScope("// @id harbor.hello", "harbor.hello", "entity.name.label");
  expectScope("// ordinary note", "ordinary", "comment.line.double-slash");
  expectScope(": Welcome %{name}.", "name", "variable.parameter");
  assert(!scopesAt(": Literal %%{name}", "name").includes("variable.parameter.tdialogue"));
  expectScope("-> Go [target:next]", "next", "entity.name.label");
  assert(!scopesAt(": Text [target:next]", "next").includes("entity.name.label.tdialogue"));
  expectScope("@branch context.coins >= -2.5e1 [target:yes] [else:no]", "coins", "variable.other.property");
  expectScope("@branch context.coins >= -2.5e1 [target:yes] [else:no]", "-2.5e1", "constant.numeric");
  expectScope("@branch context.coins >= -2.5e1 [target:yes] [else:no]", "no", "entity.name.label");
  expectScope('@action buy [id:shop.buy] [success:ok] [failure:no] {"coins":10}', "buy", "entity.name.function");
  expectScope('@action buy [id:shop.buy] [success:ok] [failure:no] {"coins":10}', '"coins"', "support.type.property-name");
  expectScope('@action buy [id:shop.buy] [success:ok] [failure:no] {"coins":10}', "10", "constant.numeric");
  expectScope('@voice {"cue":"[target:literal]"}', "target", "string.quoted.double");
  expectScope("@bind player context.player default \"Guest\"", "player", "variable.parameter");
  assert.deepEqual(scopesAt("@reason Requires 20 coins.", "20"), ["text.tdialogue", "meta.reason.tdialogue"]);
  assert.deepEqual(scopesAt(": [em]Plain[/em]", "em"), ["text.tdialogue", "meta.utterance.tdialogue"]);
  const rich = grammar.tokenizeLine("@text rich", textmate.INITIAL).ruleStack;
  expectScope(": [em]Hello[/em]", "em", "entity.name.tag", rich);
  expectScope(': [pronounce="a ] b"]Hi[/pronounce]', '"a ] b"', "string.quoted.double", rich);
  expectScope(": [pause=0.25]Wait", "0.25", "constant.numeric", rich);
  expectScope("@reason [style=warning]Wait[/style]", "warning", "string.unquoted", rich);
  assert(!scopesAt(String.raw`: \[em\]literal`, "em", rich).includes("entity.name.tag.tdialogue"));
  assert(!scopesAt("-> [pause=1]Go [target:next]", "pause", rich).includes("entity.name.tag.tdialogue"));
  assert(!scopesAt(String.raw`: \(end)`, "end").includes("keyword.control.tdialogue"));
  expectScope(": Goodbye(end)", "(end)", "keyword.control");
  const afterLine = grammar.tokenizeLine(": [em]One line[/em]", rich).ruleStack;
  expectScope(": [style=thought]Another line[/style]", "thought", "string.unquoted", afterLine);
  registry.dispose();
});
