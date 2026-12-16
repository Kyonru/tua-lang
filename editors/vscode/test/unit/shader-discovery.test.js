"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { matchOperation, complete, completion } = require("../../src/shader-graph/webview/operation-search");
const { operationFor } = require("../../src/shader-graph/webview/operation-example");
const { operationChoices } = require("../../src/shader-graph/webview/connections");

test("search intent is shared without broadening the eligible stage or ports", () => {
  const query = "linear interpolation";
  const lerp = { id: "mix", title: "Lerp", inputs: [{ type: "float" }], outputs: [{ type: "float" }], stage: "any" };
  const vec = { ...lerp, id: "lerpVec3", title: "Lerp Vec3", inputs: [{ type: "vec3" }], outputs: [{ type: "vec3" }] };
  const catalog = [lerp, vec, { ...lerp, stage: "vertex" }];
  const matches = op => matchOperation(query, op, op.title) !== undefined;
  assert.deepEqual(catalog.filter(matches), catalog);
  const input = { type: "float", stage: "pixel" };
  assert.deepEqual(operationChoices(catalog, input).filter(({ op }) => matches(op)).map(c => c.op), [lerp]);
  assert.equal(matchOperation("mix", lerp, lerp.title), 0);
  assert.equal(matchOperation("sine", lerp, lerp.title), undefined);
  assert.equal(matchOperation("resolution", { id: "screenSize" }, "Screen Size"), 2);
});

test("Tab accepts one suggestion and then resumes normal focus traversal", () => {
  const events = [];
  const search = { value: "linear interp", dataset: {}, setAttribute() {}, dispatchEvent(e) { events.push(e.type); } };
  const tab = { key: "Tab", preventDefault() {} };
  completion(search, "Lerp");
  for (const modifier of ["shiftKey", "ctrlKey", "altKey", "metaKey", "isComposing"]) {
    assert.equal(complete({ ...tab, [modifier]: true }, search), false);
  }
  assert.equal(complete({ key: "Enter" }, search), false);
  assert(complete(tab, search));
  assert.equal(search.value, "Lerp");
  completion(search, "Lerp");
  assert.equal(complete(tab, search), false);
  assert.deepEqual(events, ["input"]);
});

test("example identity follows typed operations, not custom titles or shadowed calls", () => {
  const sine = { id: "sin" };
  const output = { id: "fragmentOutput" };
  const catalog = new Map([["sin", sine], ["fragmentOutput", output]]);
  const node = { label: "Ripple", socket: { operation: "sin" } };
  assert.equal(operationFor({ node }, catalog), sine);
  assert.equal(operationFor({ node: { op: sine } }, catalog), sine);
  assert.equal(operationFor({ node, boundary: "pixel" }, catalog), output);
  assert.equal(operationFor({ node: {}, callee: { operation: "sin" } }, catalog), sine);
  assert.equal(operationFor({ node: { label: "Sine" }, callee: { name: "sin" } }, catalog), undefined);
});
