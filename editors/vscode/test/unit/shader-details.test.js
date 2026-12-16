"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { assignKeys } = require("../../src/shader-graph/layout-keys");
const { cleanAnnotations, updateDetails } = require("../../src/shader-graph/node-details");
const { Drafts } = require("../../src/shader-graph/drafts");
const { indexCards, findCards } = require("../../src/shader-graph/webview/find-index");

const key = "a".repeat(64);
const details = { label: "Sprite offset", description: "Keep <uv> & crop aligned.\nSecond line" };

test("notes merge independently, reject stale writes and clear without layout churn", () => {
  const layout = { positions: { [key]: { x: 10, y: 30 } }, collapsed: [key] };
  const before = structuredClone(layout);
  updateDetails(layout, key, { details });
  assert.deepEqual(layout.annotations[key], details);
  const other = "b".repeat(64);
  updateDetails(layout, other, { details });
  assert.throws(() => updateDetails(layout, key, { details: { label: "", description: "" } }), /another view/);
  for (const id of [other, key]) updateDetails(layout, id, { previous: details, details: { label: " ", description: "" } });
  assert.deepEqual(layout, before);
});

test("only bounded plain text and known fields survive a sidecar read", () => {
  assert.deepEqual(cleanAnnotations({ [key]: { ...details, glsl: "unused" }, bad: details }), { annotations: { [key]: details } });
  for (const value of [null, { label: "bad\nlabel", description: "" }, { label: "", description: [] },
    { label: "a".repeat(81), description: "" }, { label: "", description: "x".repeat(1501) }]) {
    assert.deepEqual(cleanAnnotations({ [key]: value }), {});
    assert.throws(() => updateDetails({}, key, { details: value }));
  }
  assert.throws(() => updateDetails({}, "__proto__", { details }));
});

test("an annotated operation can be found by note, visible label, original operation or local", () => {
  const node = { id: "1", annotation: details, label: "a - b", start: 0, end: 5 };
  const index = indexCards([{ node, title: "Subtract", resultName: "p" }], [node], node.label);
  for (const term of ["CROP aligned", "Sprite Offset", "Subtract", "p", "a - b"]) {
    assert.equal(findCards(index, term)[0].label, "Sprite offset · p");
  }
});

test("local notes survive parentheses, rename and numeric edits without sharing between identical calls", () => {
  function graph(names, layout, operand = "1.0") {
    const nodes = [{ kind: "function_definition", start: 0, end: 9 }];
    let text = "float f(){";
    for (const name of names) {
      const start = text.length;
      text += "float " + name + " = ";
      const pos = text.length;
      text += "(x - " + operand + ");";
      const parent = nodes.length;
      nodes.push({ kind: "local_declaration", parent: 0, start, end: text.length },
        { kind: "parenthesized_expression", parent, start: pos, end: text.length - 1, socket: { owner: 0, local: 0 } },
        { kind: "binary_expression", parent: parent + 1, start: pos + 1, end: text.length - 2 });
    }
    assignKeys(nodes, text, layout, new Map());
    return nodes.filter(n => n.kind === "binary_expression");
  }
  const layout = {};
  updateDetails(layout, graph(["p"])[0].detailKey, { details });
  assert.deepEqual(graph(["offset"], layout, "0.55")[0].annotation, details);
  const [first, second] = graph(["a", "b"], layout);
  assert.notEqual(first.detailKey, second.detailKey);
  assert(!first.annotation && !second.annotation);
});

test("draft descriptions use the shared revision and stay outside the operation inputs", () => {
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", inputs: [], outputs: [{ id: "out", type: "float" }] }]);
  const from = drafts.change({ type: "place", operation: "sin", x: 0, y: 0 });
  const message = { type: "annotateDraft", from, revision: 0, details };
  drafts.change(message);
  assert.deepEqual(drafts.items.get(from).annotation, details);
  assert.deepEqual(drafts.items.get(from).values, {});
  assert.throws(() => drafts.change(message), /draft changed/);
});
