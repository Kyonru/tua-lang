"use strict";

const assert = require("node:assert/strict");
const Module = require("node:module");
const test = require("node:test");

const originalLoad = Module._load;
Module._load = function (id, parent, main) {
  if (id === "vscode") return {
    workspace: {},
    Uri: { parse: (value) => ({ scheme: "file", fsPath: new URL(value).pathname }) },
  };
  return originalLoad.call(this, id, parent, main);
};
const { moduleGraphViewModel } = require("../../src/modules/view-model");
Module._load = originalLoad;

test("module exports preserve real provider, type-only facet and unavailable navigation", () => {
  const uri = "file:///game/bridge.tua";
  const provider = "file:///game/actor.luau";
  const range = { start: { line: 0, character: 0 }, end: { line: 0, character: 3 } };
  const result = moduleGraphViewModel({ graph: {
    inclusionLimited: true,
    modules: [{ uri, coverage: "record-with-dynamic-index", exports: [
      { name: "Actor", type: "{ hp: number }", typeOnly: true, uri: provider, range },
      { name: "generated", type: "number", range: null },
      { name: "invalid-fact", range },
    ] }],
    edges: [{ sourceUri: uri, specifier: "love", range,
      resolution: { status: "external", reason: "love" } }],
  } }, { uri });
  assert.equal(result.focusUri, uri);
  assert.equal(result.modules[0].coverage, "record-with-dynamic-index");
  assert.equal(result.inclusionLimited, true);
  assert.equal(result.modules[0].exports.length, 2);
  assert.equal(result.modules[0].exports[0].uri, provider);
  assert.equal(result.modules[0].exports[0].typeOnly, true);
  assert.equal(result.modules[0].exports[1].uri, null);
  assert.equal(result.edges[0].resolution.status, "external");
});
