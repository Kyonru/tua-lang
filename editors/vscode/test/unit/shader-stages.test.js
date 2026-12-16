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

test("stage connections require both snapshot endpoints, direction and exact channel type", () => {
  const { endpoints, compatible } = require("../../src/shader-graph/webview/connections");
  const make = (id, stage, type) => ({
    id, range: { start: { line: 1 } }, socket: { input: true, stage, type },
  });
  const nodes = [make("gradient", "vertex", "vec2"), make("uv", "pixel", "vec2"),
    make("blue", "pixel", "float"), make("other", "pixel", "float")];
  const entries = [
    { node: nodes[0], outputs: [{ id: "out", type: "vec2" }, { id: "x", type: "float" }, { id: "y", type: "float" }] },
    { node: nodes[1], ports: nodes.slice(1).map(input => ({ input, id: input.id, type: input.socket.type })) },
  ];
  const link = {
    sources: [
      { node: 0, expression: "gradient", ty: "vec2", channel: "out" },
      { node: 0, expression: "gradient.y", ty: "float", channel: "y" },
    ],
    inputs: [{ node: 1, ty: "vec2" }, { node: 2, ty: "float" }],
  };
  const { inputs, outputs } = endpoints(entries, nodes, 2, link);
  const whole = outputs.get("gradient:out");
  const y = outputs.get("gradient:y");
  assert.equal(y.vertexValue, "gradient.y");
  assert(compatible(whole, inputs.get("uv")));
  assert(compatible(y, inputs.get("blue")));
  assert(!compatible(whole, inputs.get("blue")));
  assert(!compatible(outputs.get("gradient:x"), inputs.get("blue")));
  assert(!compatible(y, inputs.get("other")));
  assert(!compatible(y, inputs.get("blue"), true));
  const denied = endpoints(entries, nodes, 3, { reason: "conditional" });
  assert(!compatible(denied.outputs.get("gradient:out"), denied.inputs.get("uv")));
});

test("only fold direct stage wires with visible consumers and unpinned source details", () => {
  const { stageWires } = require("../../src/shader-graph/webview/stage-wires");
  const { wireTarget } = require("../../src/shader-graph/webview/wire-drop");
  const nodes = ["gradient", "assign", "write", "read", "band", "declaration"].map(id => ({ id }));
  nodes[2].parent = 1;
  Object.assign(nodes[5], { kind: "declaration", label: "varying vec2 meshUV;" });
  const row = { route: [0, "out"], declarations: [5], writes: [2], reads: [3], name: "meshUV" };
  function project(keep = [], varying = row) {
    const entries = nodes.map(node => ({ node, ports: [] }));
    const edges = [
      { source: "gradient", target: "assign", targetHandle: "rhs" },
      { source: "write", target: "assign", targetHandle: "write" },
      { source: "read", target: "band", targetHandle: "read" },
    ];
    return stageWires(entries, edges, nodes, [varying], new Set(keep));
  }
  const edges = project();
  assert.equal(edges.length, 1);
  assert.equal(edges[0].source, "gradient");
  assert.equal(edges[0].target, "band");
  assert.equal(edges[0].label, "meshUV");
  assert.equal(wireTarget(edges[0], {}), undefined, "never insert a same-stage node across an interpolator");
  for (const blocked of [project([1]), project([3]), project([], { ...row, route: undefined }),
    project([], { ...row, reads: [3, 4] })]) {
    assert.equal(blocked.length, 3);
    assert.equal(blocked[2].source, "read");
  }
});
