"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { stageRegions } = require("../../src/shader-graph/webview/stage-layout");

function regions(options = {}, offset = 0) {
  // Pixel precedes vertex in the file and starts at the same canvas Y.
  const nodes = [
    { function: { name: "effect" }, start: 1, end: 50 },
    { parent: 0, socket: { owner: 0, stage: "pixel" } },
    { function: { name: "position" }, start: 51, end: 100 },
    { parent: 2, socket: { owner: 2, stage: "vertex" } },
  ];
  const card = (id, sourceIndex, dy) => ({
    id, width: 176, height: 80, position: { x: 10, y: 20 + dy },
    data: { sourceIndex, origin: { x: 10, y: 20 }, node: nodes[sourceIndex] },
  });
  const model = { nodes: [card("p", 1, 0), card("v", 3, offset)], edges: [{ source: "v", target: "p" }] };
  stageRegions(model, { nodes, ...options }, options.reveal);
  return model;
}

test("stage regions respect lexical owners, keep layout deltas and stay out of syntax view", () => {
  const base = regions();
  const [vertex, pixel] = base.stages;
  assert.equal(vertex.stage, "vertex");
  assert(vertex.y + vertex.height < pixel.y);
  assert.deepEqual(base.nodes.map(n => n.data.stage), ["pixel", "vertex"]);
  const moved = regions({}, 33);
  assert.equal(moved.nodes[1].position.y - moved.nodes[1].data.origin.y, 33);
  assert.deepEqual(moved.nodes[0].position, base.nodes[0].position);
  assert.equal(regions({ syntax: true }).stages, undefined);
});

test("folding filters dangling wires without shifting the other stage and source reveal reopens it", () => {
  const foldedStages = new Set(["vertex"]);
  const folded = regions({ foldedStages });
  assert.deepEqual(folded.nodes.map(n => n.id), ["p"]);
  assert.equal(folded.edges.length, 0);
  const revealed = regions({ foldedStages, reveal: 56 });
  assert.equal(revealed.nodes.length, 2);
  assert.equal(revealed.edges.length, 1);
  assert.deepEqual(revealed.nodes[0].position, folded.nodes[0].position);
});
