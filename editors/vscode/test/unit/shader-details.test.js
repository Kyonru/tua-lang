"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { assignKeys } = require("../../src/shader-graph/layout-keys");
const { cleanAnnotations, updateDetails } = require("../../src/shader-graph/node-details");
const { Drafts } = require("../../src/shader-graph/drafts");
const { encode, paste } = require("../../src/shader-graph/fragments");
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
  target.uniform.outside = [1];
  assert.equal(renameTarget({ node: target }, []).name, "time", "the other stage does not shadow it");
  const op = { outputs: [{ id: "out", type: "vec2" }, { id: "x", type: "float" }] };
  assert.deepEqual(renameTarget({ node: { op } }, []), { kind: "draft", name: "" });
  assert.equal(renameTarget({ node: { op: { ...op, love: true } } }, []), undefined);
  assert.equal(renameTarget({ node: { op: { outputs: [{ id: "x", type: "float" }] } } }, []), undefined);
});

const { draftDetails, extractedDetails, mappedDetails, connectedDetails } = require("../../src/shader-graph/draft-details");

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

function fragmentDrafts() {
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", title: "Sine", stage: "any",
    inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }] }]);
  return drafts;
}

test("duplicate and paste keep independent details on linked source and draft operations", () => {
  const drafts = fragmentDrafts();
  const source = { id: "source", operation: "sin", values: {}, links: {} };
  const nodes = [{ id: source.id, socket: { type: "float", stage: "pixel" }, annotation: details, detailKey: key }];
  const id = drafts.change({ type: "place", operation: "sin", x: 150, y: 0 });
  const note = { label: "", description: "Second wave" };
  drafts.change({ type: "annotateDraft", from: id, revision: 0, details: note });
  drafts.wire({ from: source.id, output: "out", target: id, input: "angle", documentVersion: 3, epoch: drafts.epoch }, nodes);
  const items = [{ id, x: 150, y: 0 }, { id: source.id, x: 0, y: 0 }];
  const text = encode(items, drafts, [source], nodes, 3);
  assert.equal(text.includes(key), false);
  const [a, b] = paste(text, drafts, nodes, 3);
  assert.equal(drafts.items.get(a).links.angle.from, b);
  assert.deepEqual(drafts.items.get(a).annotation, note);
  assert.deepEqual(drafts.items.get(b).annotation, details);
  const label = { label: "Edited copy", description: "" };
  drafts.change({ type: "annotateDraft", from: b, revision: drafts.items.get(b).revision, details: label });
  assert.deepEqual(drafts.items.get(b).annotation, label);
  assert.deepEqual(nodes[0].annotation, details);
  assert.deepEqual(drafts.items.get(id).annotation, note);
  const other = fragmentDrafts();
  const [c, d] = paste(text, other, [], 5, 1, { x: 60, y: 80 });
  assert.equal(other.items.get(c).links.angle.from, d);
  assert.deepEqual(other.items.get(c).annotation, note);
  assert.deepEqual(other.items.get(d).annotation, details);
  const copy = encode([{ id: b, x: 0, y: 0 }], drafts, [], nodes, 3);
  const [again] = paste(copy, other, [], 5);
  assert.deepEqual(other.items.get(again).annotation, label);
});

test("clipboard accepts older cards and rejects invalid notes without a partial paste", () => {
  const drafts = fragmentDrafts();
  const card = { operation: "sin", values: {}, links: {}, x: 1, y: 2 };
  const clip = cards => JSON.stringify({ format: "tua.shader-graph", version: 1, cards });
  const [id] = paste(clip([card]), drafts, [], 1);
  assert.equal(drafts.items.get(id).annotation, undefined);
  assert.equal(encode([{ id, x: 1, y: 2 }], drafts, [], [], 1), clip([card]));
  const before = structuredClone([drafts.items, drafts.next, drafts.epoch]);
  for (const annotation of [null, [], {}, { ...details, label: "bad\nlabel" }, { ...details, description: 5 },
    { ...details, description: "x".repeat(1501) }, { ...details, detailKey: key }]) {
    const invalid = clip([{ ...card, annotation: details }, { ...card, annotation }]);
    assert.throws(() => paste(invalid, drafts, [], 1), /Invalid or unsupported/);
    assert.deepEqual([drafts.items, drafts.next, drafts.epoch], before);
  }
});

test("extraction maps nested and repeated labeled nodes by ID and helper range only", () => {
  const before = [
    { id: "a", annotation: details },
    { id: "b", annotation: { label: "Right", description: "Second call" } },
    { id: "outside", annotation: { label: "Elsewhere", description: "" } },
  ];
  const prefix = "float pair() {\r\n    /* 🐟 */ return ";
  const source = prefix + "sin(0.5) + sin(0.5);\r\n}\r\n";
  const position = col => ({ line: 1, character: "    /* 🐟 */ return ".length + col });
  const moved = (id, col, length, kind = "function_call") => ({ id, kind, range: { start: position(col), end: position(col + length) } });
  const patch = { newText: source, extractedRanges: [moved("b", 11, 8), moved("a", 4, 3, "number_literal"), moved("other", 0, 8)] };
  const start = 35 + prefix.length;
  const nodes = [
    { kind: "function_call", start, end: start + 8 },
    { kind: "number_literal", start: start + 4, end: start + 7, parent: 0 },
    { kind: "function_call", start: start + 11, end: start + 19 },
    { kind: "argument_list", start: start + 4, end: start + 7, parent: 0 },
    { kind: "function_call", start: start + 36, end: start + 42 },
  ];
  const text = " ".repeat(35) + source + "float f() { return pair(); }";
  const layout = { annotations: { [key]: details } };
  const notes = extractedDetails(before, patch, 35);
  assert.equal(extractedDetails([], patch, 35), undefined);
  assert.equal(extractedDetails(before, { newText: source }, 35), undefined);
  const after = structuredClone(nodes);
  assignKeys(after, text, layout, new Map());
  const changes = connectedDetails(after, notes, { exact: true });
  assert.equal(changes.size, 2);
  for (const [id, change] of changes) updateDetails(layout, id, change);
  assignKeys(nodes, text, layout, new Map());
  assert.deepEqual(nodes.map(n => n.annotation), [undefined, details, before[1].annotation, undefined, undefined]);
  assert.deepEqual(layout.annotations[key], details, "original layout remains available to undo");
  assert.equal(connectedDetails(after, extractedDetails(before, patch, 0), { exact: true }).size, 0);
});

test("detach keeps independent notes for the private tree and both identical caller slots", () => {
  const left = { label: "Left", description: "Shared" };
  const right = { label: "Right", description: "Only detach this one" };
  const original = [details, left, right].map((annotation, i) => ({ annotation, detailKey: String(i).repeat(64) }));
  const layout = { annotations: Object.fromEntries(original.map(n => [n.detailKey, n.annotation])) };
  const patch = { detachedNodes: [[0, 1], [1, 2], [2, 3]] };
  const notes = mappedDetails(original, patch);
  const after = [original[0], ...["b", "c", "d"].map(letter => ({ detailKey: letter.repeat(64) }))];
  const changes = connectedDetails(after, notes, { exact: true });
  assert.equal(changes.size, 3);
  for (const [id, change] of changes) updateDetails(layout, id, change);
  assert.deepEqual(after.map(n => layout.annotations[n.detailKey]), [details, details, left, right]);
  const privateKey = after[1].detailKey;
  updateDetails(layout, privateKey, { previous: details, details: { label: "Private", description: "" } });
  assert.deepEqual(original.map(n => layout.annotations[n.detailKey]), [details, left, right]);
  assert.equal(layout.annotations[privateKey].label, "Private");
  assert.equal(mappedDetails([{}], patch), undefined);
  assert.equal(mappedDetails(original, {}), undefined);
});

test("interface edits keep call and port notes distinct when control comments shift indices", () => {
  const notes = [details, { label: "Day", description: "First call" }, { label: "Night", description: "Second call" }];
  const old = notes.map(annotation => ({ annotation }));
  const patch = { mappedNodes: [[0, 0], [1, 2], [2, 3]] };
  const next = ["a", "b", "c", "d"].map(letter => ({ detailKey: letter.repeat(64) }));
  const changes = connectedDetails(next, mappedDetails(old, patch), { exact: true });
  const layout = {};
  for (const [id, change] of changes) updateDetails(layout, id, change);
  assert.deepEqual(next.map(n => layout.annotations[n.detailKey]), [details, undefined, notes[1], notes[2]]);
  assert.equal(mappedDetails([{}, {}, {}], patch), undefined);
});

test("verified rename and scalar edits retain dependent notes without guessing on source replacements", () => {
  const project = (source, layout) => {
    const nodes = [
      { kind: "binary_expression", start: 0, end: source.length },
      { kind: "identifier", parent: 0, start: 0, end: source.indexOf(" ") },
      { kind: source.includes("-") ? "unary_expression" : "number_literal", parent: 0,
        start: source.lastIndexOf(" ") + 1, end: source.length },
    ];
    assignKeys(nodes, source, layout, new Map());
    return nodes;
  };
  const layout = {};
  const before = project("amount * 0.5", layout);
  const value = { label: "Factor", description: "Scale the result" };
  updateDetails(layout, before[0].detailKey, { details });
  updateDetails(layout, before[2].detailKey, { details: value });
  const annotated = project("amount * 0.5", layout);
  assert.equal(mappedDetails(annotated, {}), undefined);
  for (const text of ["gain * 0.5", "amount * -0.5"]) {
    const notes = mappedDetails(annotated, { preserveSlots: true });
    const changes = connectedDetails(project(text, layout), notes, { exact: true });
    for (const [id, change] of changes) updateDetails(layout, id, change);
    assert.deepEqual(project(text, layout).map(n => n.annotation), [details, undefined, value]);
    assert.equal(connectedDetails(project(text, layout), notes, { exact: true }).size, 0);
  }
});
