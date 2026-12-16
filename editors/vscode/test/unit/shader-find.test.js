"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { indexCards, findCards } = require("../../src/shader-graph/webview/find-index");

function example() {
  const nodes = [{ id: "fn", function: { name: "effect" } }];
  const entries = [];
  let text = "";
  function card(id, title, label, resultName) {
    const node = { id, parent: 0, start: text.length, end: text.length + label.length, label,
      range: { start: { line: nodes.length } } };
    text += label + "\n";
    entries.push({ node, title, resultName, sourceIndex: nodes.length });
    nodes.push(node);
  }
  card("a", "Subtract", "uv - vec2(0.5, 0.39)", "p");
  card("b", "Wave", "tuaPresetWave(image, p, time)", "sky");
  card("c", "Wave", "tuaPresetWave(image, q, time)", "reflection");
  card("d", "time", "extern number time;");
  nodes[4].uniform = { name: "time" };
  nodes[4].parent = undefined;
  entries.push({ node: { id: "draft", kind: "draft", label: "Sine", resultName: "pulse" } });
  return indexCards(entries.reverse(), nodes, text);
}

test("Find in Graph orders identical calls by source and distinguishes their results", () => {
  assert.deepEqual(findCards(example(), " WaVE ").map(c => [c.label, c.location]),
    [["Wave · sky", "effect · L3"], ["Wave · reflection", "effect · L4"]]);
  assert.deepEqual(findCards(example(), "wave reflection").map(c => c.id), ["c"]);
});

test("exact local and parameter names take priority over reads and partial names", () => {
  const index = example();
  assert.deepEqual(findCards(index, "p").map(c => c.id), ["a"]);
  assert.deepEqual(findCards(index, "time").map(c => c.location), ["Global · L5"]);
  assert.equal(findCards(index, "uv - vec2(0.5,   0.39)")[0].id, "a");
  assert.equal(findCards(index, "subtr")[0].id, "a");
  assert.equal(findCards(index, "pulse")[0].location, "Draft");
  assert.equal(findCards(index, "sin")[0].id, "draft");
  assert.deepEqual(findCards(index, " "), []);
  assert.deepEqual(findCards(index, ".*["), []);
});

test("search includes offscreen matches and rebuilding the index drops old ranges", () => {
  const entries = Array.from({ length: 1000 }, (_, i) => ({
    node: { id: String(i), kind: "draft", label: "Cosine", resultName: "value" + i },
  }));
  const first = indexCards(entries, [], "");
  assert.equal(findCards(first, "cosine").length, 1000);
  assert.equal(findCards(first, "value999")[0].id, "999");
  entries.pop();
  assert.deepEqual(findCards(indexCards(entries, [], ""), "value999"), []);
});
