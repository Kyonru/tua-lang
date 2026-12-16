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

test("Inspector renames the resolved initializer, including folded cards and reads", () => {
  const { renameTarget } = require("../../src/shader-graph/node-details");
  const local = { kind: "identifier", label: "p" };
  const init = { id: "init", socket: { local: 0 } };
  const nodes = [local, init];
  const expected = { kind: "local", name: "p", target: init };
  assert.deepEqual(renameTarget({ node: {}, outputSource: init }, nodes), expected);
  assert.deepEqual(renameTarget({ node: { socket: { binding: 1 } } }, nodes), expected);
  assert.equal(renameTarget({ node: local, resultName: "p" }, nodes), undefined);
  assert.equal(renameTarget({ node: { kind: "parameter_declaration", label: "vec2 p" } }, nodes), undefined);
});

test("Inspector offers only supported draft and uniform operations", () => {
  const { renameTarget } = require("../../src/shader-graph/node-details");
  const target = { uniform: { name: "time" }, control: { ty: "float" } };
  assert.deepEqual(renameTarget({ node: { uniformSource: 0 } }, [target]), { kind: "uniform", name: "time", target });
  assert.equal(renameTarget({ node: { uniform: target.uniform } }, []), undefined);
  target.uniform.shadowed = [1];
  assert.equal(renameTarget({ node: target }, []), undefined);
  const op = { outputs: [{ id: "out", type: "vec2" }, { id: "x", type: "float" }] };
  assert.deepEqual(renameTarget({ node: { op } }, []), { kind: "draft", name: "" });
  assert.equal(renameTarget({ node: { op: { ...op, love: true } } }, []), undefined);
  assert.equal(renameTarget({ node: { op: { outputs: [{ id: "x", type: "float" }] } } }, []), undefined);
});

const { draftDetails, connectedDetails } = require("../../src/shader-graph/draft-details");

test("annotated chains request source ranges without sending note text to the planner", () => {
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }] }]);
  const place = () => drafts.change({ type: "place", operation: "sin", x: 10, y: 20 });
  const from = place();
  const to = place();
  const other = place();
  const link = target => drafts.wire({ from, target, output: "out", input: "angle", epoch: drafts.epoch }, []);
  link(to);
  link(other);
  const plan = () => drafts.proposal({ from: to, output: "out", epoch: drafts.epoch });
  assert.equal(plan().trackOrigins, undefined);
  drafts.change({ type: "annotateDraft", from, revision: 0, details });
  const chain = plan();
  assert.equal(chain.trackOrigins, true);
  assert(!JSON.stringify(chain).includes(details.label));
  assert.throws(() => draftDetails(chain, drafts.items, { newText: "sin(sin(0.0))" }, 0), /Update the Tua server/);
  drafts.consume(chain);
  assert.equal(drafts.items.has(to), false);
  assert.deepEqual(drafts.items.get(from).annotation, details, "shared upstream draft keeps its own note");
});

test("connected annotations follow exact UTF-16 spans, folded parentheses and identical sibling calls", () => {
  const prefix = "vec2 tmp;\r\n/* 🐟 */ ";
  const expression = "(sin(0.0) + sin(0.0))";
  const offset = 12;
  const start = offset + prefix.length;
  const right = { label: "Right", description: "Second sine" };
  const parent = { label: "Sum", description: "" };
  const cards = new Map([["a", { annotation: right }], ["b", { annotation: details }], ["c", { annotation: parent }]]);
  const chain = { trackOrigins: true, nodes: [...cards.keys()].map(id => ({ id })) };
  const position = column => ({ line: 1, character: "/* 🐟 */ ".length + column });
  const span = (index, a, b) => ({ index, range: { start: position(a), end: position(b) } });
  const patch = { newText: prefix + expression, draftRanges: [span(1, 1, 9), span(0, 12, 20), span(2, 0, 21)] };
  const notes = draftDetails(chain, cards, patch, offset);
  const nodes = [
    { kind: "parenthesized_expression", start, end: start + expression.length },
    { kind: "binary_expression", parent: 0, start: start + 1, end: start + expression.length - 1 },
    { kind: "function_call", parent: 1, start: start + 1, end: start + 9 },
    { kind: "function_call", parent: 1, start: start + 12, end: start + 20 },
  ];
  const source = " ".repeat(offset) + patch.newText;
  const reopened = structuredClone(nodes);
  assignKeys(nodes, source, {}, new Map());
  const changes = connectedDetails(nodes, notes);
  assert.equal(changes.size, 3);
  const layout = {};
  for (const [id, change] of changes) updateDetails(layout, id, change);
  assignKeys(reopened, source, layout, new Map());
  assert.deepEqual(reopened.map(n => n.annotation), [undefined, parent, details, right]);
  assert.equal(connectedDetails(nodes, draftDetails(chain, cards, patch, offset + 100)).size, 0);
});

test("a split and its input sharing one expression keep both notes or reject before applying", () => {
  const cards = new Map([
    ["uv", { annotation: { label: "Surface", description: "Texture coordinates" } }],
    ["split", { annotation: { label: "Separate", description: "Take X" } }],
  ]);
  const chain = { trackOrigins: true, nodes: [{ id: "uv" }, { id: "split" }] };
  const range = { start: { line: 0, character: 0 }, end: { line: 0, character: 2 } };
  const patch = { newText: "uv", draftRanges: [{ index: 0, range }, { index: 1, range }] };
  const notes = draftDetails(chain, cards, patch, 0);
  const changes = connectedDetails([{ start: 0, end: 2, detailKey: key }], notes);
  assert.deepEqual(changes.get(key).details, { label: "Surface · Separate", description: "Texture coordinates\n\nTake X" });
  cards.get("split").annotation.description = "a".repeat(1500);
  assert.throws(() => draftDetails(chain, cards, patch, 0), /Shorten/);
});
