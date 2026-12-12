"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const manifest = require("../../package.json");
const { isTuaDocument, isTypedSourcePath } = require("../../src/shared/documents");
const { sourceLocation } = require("../../src/workspace/console-buffer");

test("both authored Luau suffixes use the Tua language and activate the extension", () => {
  const language = manifest.contributes.languages.find(language => language.id === "tua");
  for (const extension of [".tua", ".luau"]) {
    assert(language.extensions.includes(extension));
    assert(manifest.activationEvents.includes(`workspaceContains:**/*${extension}`));
    const fileName = `/project/src/player${extension}`;
    assert(isTypedSourcePath(fileName));
    assert(isTuaDocument({ languageId: "plaintext", fileName, uri: { scheme: "file" } }));
    assert.deepEqual(sourceLocation(`src/player${extension}:5:6`, "/project"),
      { path: "/project/src/player" + extension, line: 4, character: 5 });
  }
  assert(!isTypedSourcePath("player.lua"));
  assert(!isTypedSourcePath("player.luau.bak"));
  assert(!isTuaDocument({ languageId: "plaintext", fileName: "/project/player.luau", uri: { scheme: "https" } }));
});
