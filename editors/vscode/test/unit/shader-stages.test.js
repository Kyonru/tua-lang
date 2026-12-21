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

test("stage wire metadata preserves varying name, write, read, and folded diagnostic count", () => {
  const { stageWires } = require("../../src/shader-graph/webview/stage-wires");
  const nodes = ["gradient", "assign", "write", "read1", "read2", "band1", "band2", "declaration"].map(id => ({ id }));
  nodes[2].parent = 1;
  Object.assign(nodes[7], { kind: "declaration", label: "varying vec2 meshUV;" });
  const row = { route: [0, "out"], declarations: [7], writes: [2], reads: [3, 4], name: "meshUV", types: ["vec2"], expression: "gradient" };
  const entries = nodes.map(node => ({ node, ports: [] }));
  const edges = [
    { source: "gradient", target: "assign", targetHandle: "rhs" },
    { source: "write", target: "assign", targetHandle: "write" },
    { source: "read1", target: "band1", targetHandle: "read1" },
    { source: "read2", target: "band2", targetHandle: "read2" },
  ];
  const folded = stageWires(entries, edges, nodes, [row], new Set());
  assert.equal(folded.length, 2);
  assert.equal(folded[0].data.varying, "meshUV");
  assert.equal(folded[0].data.read, 3);
  assert.equal(folded[1].data.read, 4);
  assert.equal(folded[0].data.write, 2);
  assert.equal(folded[0].data.readCount, 2);
  assert.equal(folded[0].data.expression, "gradient");

  // Stage regions preserve edge.data and surface diagnostic counts on folded stages.
  const model = regions({ foldedStages: new Set(["vertex"]) });
  assert.equal(model.stages[0].diagnosticCount, 0);
  const diagNodes = [
    { function: { name: "position" }, start: 1, end: 50 },
    { parent: 0, socket: { owner: 0, stage: "vertex" }, diagnostics: [{ text: "bad type", line: 1 }] },
    { function: { name: "effect" }, start: 51, end: 100 },
    { parent: 2, socket: { owner: 2, stage: "pixel" } },
  ];
  const diagModel = {
    nodes: [
      { id: "v", width: 176, height: 80, position: { x: 10, y: 20 }, data: { sourceIndex: 1, origin: { x: 10, y: 20 }, node: diagNodes[1] } },
      { id: "p", width: 176, height: 80, position: { x: 10, y: 20 }, data: { sourceIndex: 3, origin: { x: 10, y: 20 }, node: diagNodes[3] } },
    ],
    edges: [{ source: "v", target: "p", interpolated: true, label: "meshUV", data: { varying: "meshUV", read: 3 } }],
  };
  stageRegions(diagModel, { nodes: diagNodes, foldedStages: new Set(["vertex"]) });
  assert.equal(diagModel.stages[0].diagnosticCount, 1);
  assert.equal(diagModel.edges.length, 0);
});

test("reusable varyings exclude conditional, engine and ambiguous rows", () => {
  const { reusableVaryings, ownedVarying } = require("../../src/shader-graph/webview/varyings");
  const safe = { name: "meshUV", types: ["vec2"], declarations: [1], writes: [2], reads: [3], unresolved: [], route: [0, "out"], expression: "gradient" };
  const conditional = { ...safe, name: "cond", conditional: true };
  const engine = { ...safe, name: "VaryingColor", engine: true };
  const unresolved = { ...safe, name: "helper", unresolved: [4] };
  assert(ownedVarying(safe));
  assert(!ownedVarying(conditional));
  assert(!ownedVarying(engine));
  assert(!ownedVarying(unresolved));
  const matches = reusableVaryings({ varyings: [safe, conditional, engine, unresolved] }, "gradient", "vec2");
  assert.deepEqual(matches.map(r => r.name), ["meshUV"]);
  assert.deepEqual(reusableVaryings({ varyings: [safe] }, "gradient", "vec3"), []);
});

test("vec3 and vec4 stage wires require exact matching types without implicit casts", () => {
  const { endpoints, compatible } = require("../../src/shader-graph/webview/connections");
  const make = (id, stage, type) => ({
    id, range: { start: { line: 1 } }, socket: { input: true, stage, type },
  });
  const nodes = [
    make("tint", "vertex", "vec4"),
    make("color3", "pixel", "vec3"),
    make("color4", "pixel", "vec4"),
    make("alpha", "pixel", "float"),
  ];
  const entries = [
    { node: nodes[0], outputs: [{ id: "out", type: "vec4" }, { id: "rgb", type: "vec3" }, { id: "a", type: "float" }] },
    { node: nodes[1], ports: nodes.slice(1).map(input => ({ input, id: input.id, type: input.socket.type })) },
  ];
  const link = {
    sources: [
      { node: 0, expression: "tint", ty: "vec4", channel: "out" },
      { node: 0, expression: "tint.rgb", ty: "vec3", channel: "rgb" },
      { node: 0, expression: "tint.a", ty: "float", channel: "a" },
    ],
    inputs: [{ node: 1, ty: "vec3" }, { node: 2, ty: "vec4" }, { node: 3, ty: "float" }],
  };
  const { inputs, outputs } = endpoints(entries, nodes, 1, link);
  assert(compatible(outputs.get("tint:out"), inputs.get("color4")));
  assert(compatible(outputs.get("tint:rgb"), inputs.get("color3")));
  assert(compatible(outputs.get("tint:a"), inputs.get("alpha")));
  assert(!compatible(outputs.get("tint:out"), inputs.get("color3")));
  assert(!compatible(outputs.get("tint:rgb"), inputs.get("color4")));
  assert(!compatible(outputs.get("tint:rgb"), inputs.get("alpha")));
  // Reversed direction is always refused.
  assert(!compatible({ node: nodes[2], port: { id: "out", type: "vec4" }, stage: "pixel" },
    { node: nodes[0], type: "vec4", stage: "vertex" }));
});

test("stage wire diagnostics follow each endpoint line, including statement-level anchors", () => {
  const { siteDiagnostics } = require("../../src/shader-graph/webview/varyings");
  const at = (id, line, extra = {}) => ({ id, range: { start: { line } }, ...extra });
  const nodes = [
    at("decl", 1),
    at("write", 5),
    at("read", 9),
    // attachDiagnostics may anchor a validator line to the enclosing statement.
    at("statement", 9, { diagnostics: [{ line: 9, text: "cannot convert", label: "LÖVE · pixel" }] }),
    at("other", 12, { diagnostics: [{ line: 12, text: "unrelated" }] }),
    at("write-again", 5, { diagnostics: [{ line: 5, text: "bad write" }, { line: 5, text: "bad write" }] }),
  ];
  const row = { declarations: [0], writes: [1], reads: [2], unresolved: [] };
  const found = siteDiagnostics({ nodes }, row);
  assert.deepEqual(found.map(d => [d.text, d.node.id]), [["cannot convert", "read"], ["bad write", "write"]]);
});
