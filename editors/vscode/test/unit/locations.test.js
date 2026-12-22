"use strict";

const assert = require("node:assert/strict");
const Module = require("node:module");
const test = require("node:test");

class TabInputText {
  constructor(uri) { this.uri = uri; }
}

const file = path => ({ scheme: "file", toString: () => `file://${path}` });
const outer = file("/workspace/src/main.tua");
const nested = file("/workspace/game/src/main.luau");
const window = {
  activeTextEditor: { document: { uri: outer } },
  tabGroups: { activeTabGroup: { activeTab: { input: new TabInputText(nested) } } },
};

const originalLoad = Module._load;
Module._load = function (id, ...args) {
  return id === "vscode" ? { window, TabInputText } : originalLoad.call(this, id, ...args);
};
const { activeFileUri } = require("../../src/shared/locations");
Module._load = originalLoad;

test("project commands prefer the active text tab over a stale activeTextEditor", () => {
  assert.equal(activeFileUri(), nested.toString());
  window.tabGroups.activeTabGroup.activeTab.input = {};
  assert.equal(activeFileUri(), outer.toString());
});
