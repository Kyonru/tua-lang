"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");

const path = require("node:path");
const { positionAfter, requestPlan } = require("../../scripts/lsp-profile-common");

test("positionAfter converts the end of a multiline needle", () => {
  const source = [
    "local value = call(",
    '  "first",',
    "  second",
    ")",
  ].join("\n");

  assert.deepEqual(positionAfter(source, 'call(\n  "first",'), {
    line: 1,
    character: 10,
  });
});

test("positionAfter rejects a missing needle", () => {
  assert.throws(
    () => positionAfter("local value = 1", "missing"),
    /needle not found in source: missing/,
  );
});

test("definition timing uses an authored source instead of an imported host runtime", () => {
  const root = path.resolve("fixture");
  const main = {
    path: path.join(root, "main.lua"),
    uri: "file:///main.lua",
    text: 'local Screens = require("tuascreens")\nlocal player = require("player")',
  };
  const player = { path: path.join(root, "player.lua"), uri: "file:///player.lua", text: "return {}" };
  const definition = files => requestPlan(main, files, { sourceRoot: root })
    .find(item => item.label === "definition").params.position;
  assert.equal(definition([main, player]).line, 1);
  assert.deepEqual(definition([main]), { line: 1, character: 6 });
});
