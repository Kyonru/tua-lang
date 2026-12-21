"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { projectFlow, canLink } = require("../../src/shader-graph/webview/projection");

function project(layout, canSaveLayout = true) {
  return projectFlow({
    nodes: [
      { id: "0", key: "statement" },
      { id: "0.0", key: "expression", parent: 0 },
      { id: "0.0.0", key: "number", parent: 1, expressionInput: true },
      { id: "0.0.1", parent: 1, expressionInput: true },
      { id: "1", key: "next" },
    ],
    documentVersion: 12,
    layout: { collapsed: [], positions: {}, ...layout },
    canSaveLayout,
  });
}

test("flow inputs point into their consumer and preserve source order", () => {
  const { nodes, edges } = project();
  assert.deepEqual(edges.map(edge => [edge.source, edge.target, edge.className]), [
    ["0.0", "0", "structure"], ["0.0.0", "0.0", "expression"], ["0.0.1", "0.0", "expression"],
  ]);
  assert(nodes[2].position.x < nodes[1].position.x);
  assert(nodes[2].position.y < nodes[1].position.y);
  assert(nodes[1].position.y < nodes[3].position.y);
  assert(nodes[3].position.y < nodes[4].position.y);
  assert.equal(nodes[2].data.documentVersion, 12);
  assert.equal(nodes[3].draggable, false);
  assert(project({}, false).nodes.every(node => !node.draggable));
});

test("saved offsets move only the matched node and collapsed inputs leave no dangling wires", () => {
  const before = project().nodes;
  const { nodes, edges } = project({ positions: { expression: { x: 50, y: -20 } } });
  assert.deepEqual(nodes[1].position, { x: before[1].position.x + 50, y: before[1].position.y - 20 });
  assert.deepEqual(nodes[1].data.origin, before[1].position);
  assert.deepEqual(nodes[2].position, before[2].position);
  assert.deepEqual(edges, project().edges);
  const collapsed = project({ collapsed: ["expression"] });
  assert.deepEqual(collapsed.nodes.map(node => node.id), ["0", "0.0", "1"]);
  assert.deepEqual(collapsed.edges.map(edge => edge.source), ["0.0"]);
});

test("operand sockets address the original nodes and persist shared scalar bindings", () => {
  const wire = { block: 2, statement: 24, scalar: "float" };
  const source = { id: "a", numeric: true, wire: { ...wire, name: "gain" } };
  const target = { id: "b", expressionInput: true, wire: { ...wire, statement: 55 } };
  assert(canLink(source, target, 0));
  assert(!canLink(source, { ...target, wire: { ...target.wire, scalar: "int" } }, 0));
  assert(!canLink(source, { ...target, wire: { ...target.wire, block: 3 } }, 0));
  assert(!canLink(source, { ...target, wire: { ...target.wire, statement: 12 } }, 0));
  const data = projectFlow({
    nodes: [source, { id: "op", kind: "binary_expression", operator: "*" },
      { id: "left", parent: 1 }, { ...target, parent: 1, wire: { ...target.wire, binding: 0 } }],
    layout: { collapsed: [], positions: {} },
  });
  const op = data.nodes.find(node => node.id === "op");
  assert.equal(op.data.title, "Multiply");
  assert.deepEqual(op.data.ports.map(port => port.label), ["A", "B"]);
  assert.deepEqual(data.edges.find(edge => edge.id === "b"),
    { id: "b", source: "a", target: "op", targetHandle: "b", className: "shared" });
  assert(!data.nodes.some(node => node.id === "b"));
});

test("subgraph views retain original indices, scope boundaries and call navigation", () => {
  const { accepts } = require("../../src/shader-graph/webview/palette");
  const nodes = [
    { id: "0", kind: "function_definition", function: { name: "gain", parameter: "level", reusable: true } },
    { id: "0.0", kind: "return_statement", parent: 0 },
    { id: "0.0.0", kind: "identifier", label: "level", parent: 1, floatOwner: 0 },
    { id: "1", kind: "function_definition", function: { name: "effect" } },
    { id: "1.0", kind: "function_call", callee: 0, parent: 3 },
    { id: "1.0.0", kind: "identifier", label: "gain", parent: 4 },
    { id: "1.0.1", kind: "number_literal", numeric: true, floatOwner: 3, parent: 4 },
  ];
  const model = scope => projectFlow({ nodes, scope, layout: { positions: {}, collapsed: [] } });
  const helper = model(0);
  assert.deepEqual(helper.nodes.map(n => n.id), ["0.0", "0.0.0"]);
  assert(helper.nodes[1].position.y < helper.nodes[0].position.y);
  assert.equal(helper.nodes[1].handles[0].position, "bottom");
  assert.equal(helper.nodes[0].handles[0].position, "top");
  assert.deepEqual(helper.edges.map(edge => edge.target), ["0.0"]);
  const instance = model(3).nodes[1].data;
  assert.equal(instance.title, "gain");
  assert.equal(instance.category, "Subgraph");
  assert.equal(instance.ports[0].label, "level");
  assert(accepts(nodes[6], "call:gain", nodes));
  assert(!accepts(nodes[2], "call:gain", nodes));
  assert(accepts(nodes[2], "multiply", nodes));
  assert(!accepts(nodes[3], "multiply", nodes));
});

test("compact built-ins keep argument IDs and share one extern across multiple ports", () => {
  const uniform = { name: "time", type: "number", external: true, connectable: true, shadowed: [] };
  const builtin = { title: "Mix", inputs: ["A", "B", "Factor"], output: "Result" };
  const nodes = [
    { id: "u", kind: "declaration", uniform },
    { id: "decl", kind: "declarator_list", parent: 0 },
    { id: "name", kind: "identifier", label: "time", parent: 1 },
    { id: "f", kind: "function_definition", function: { name: "effect" }, start: 21, end: 100 },
    { id: "call", kind: "function_call", builtin, parent: 3 },
    { id: "mix", kind: "identifier", label: "mix", parent: 4 },
    { id: "args", kind: "argument_list", parent: 4 },
    { id: "a", kind: "identifier", label: "time", uniformSource: 0, parent: 6, start: 42, end: 46 },
    { id: "b", kind: "identifier", label: "time", uniformSource: 0, parent: 6, start: 48, end: 52 },
    { id: "v", kind: "number_literal", numeric: true, label: "0.5", parent: 6, start: 54, end: 57,
      wire: { scalar: "float" }, expressionInput: true, floatOwner: 3 },
  ];
  const project = options => projectFlow({ nodes, layout: { positions: {}, collapsed: [] }, ...options });
  for (const view of [project(), project({ scope: 3 })]) {
    assert.deepEqual(view.nodes.map(n => n.id), ["u", "f", "call"]);
    assert.equal(view.nodes[0].data.category, "Extern");
    const call = view.nodes[2].data;
    assert.equal(call.title, "Mix");
    assert.deepEqual(call.ports.map(p => [p.label, p.id, p.inline]), [["A", "a", false], ["B", "b", false], ["Factor", "v", true]]);
    assert.deepEqual(view.edges.filter(e => e.source === "u").map(e => e.targetHandle), ["a", "b"]);
    assert(!view.edges.some(e => e.source === "v"));
  }
  assert.equal(project({ syntax: true }).nodes.length, nodes.length);
  assert(canLink(nodes[0], nodes[9], 0));
  assert(!canLink({ uniform: { ...uniform, shadowed: [3] } }, nodes[9], 0));
  assert(!canLink({ ...nodes[4], start: 30, end: 60, wire: { scalar: "float" } }, nodes[9], 4));
});

function mockTemplates() {
  const { configurePresets, templates } = require("../../src/shader-graph/presets");
  const items = [["Wave", "UV", "strength", "0.025"], ["Posterize", "Color", "levels", "4.0"],
    ["Opacity Fade", "Composite", "opacity", "0.45"]].map(([title, category, label, value]) => ({
    symbol: "tua" + title.replaceAll(" ", ""), helper: "vec4 helper() { return vec4(1.0); }",
    op: { id: "sample:" + title.toLowerCase().replaceAll(" ", "-"), title, category, stage: "pixel",
      inputs: [{ label, type: "float", default: value }], outputs: [{ id: "out", type: "vec4" }] },
  }));
  configurePresets(items);
  return [...templates.values()];
}

test("the server catalog supplies searchable controls and typed helper instances", () => {
  const [wave] = mockTemplates();
  const { matchesPreset } = require("../../src/shader-graph/presets");
  assert(matchesPreset(wave, "Strength"));
  assert(!matchesPreset(wave, "levels"));
  const nodes = [
    { id: "def", kind: "function_definition", function: { name: "tuaWave", inputs: ["tex", "strength"], output: "vec4" } },
    { id: "call", kind: "function_call", callee: 0 },
    { id: "name", parent: 1, kind: "identifier", label: "tuaWave" },
    { id: "args", parent: 1, kind: "argument_list" },
    { id: "tex", parent: 3, kind: "identifier", label: "tex" },
    { id: "value", parent: 3, kind: "number_literal", numeric: true, label: "0.025" },
  ];
  const project = syntax => projectFlow({ nodes, syntax, layout: { positions: {}, collapsed: [] } });
  const instance = project(false).nodes[1].data;
  assert.equal(instance.title, "Wave");
  assert.equal(instance.family, "UV");
  assert.equal(instance.output, "vec4");
  assert.deepEqual(instance.ports.map(p => [p.label, p.inline]), [["tex", false], ["strength", true]]);
  assert.equal(project(true).nodes.length, nodes.length);
});

test("a recognized Pixelate operation keeps its own family when a preset shares the GLSL name", () => {
  const nodes = [
    { id: "def", kind: "function_definition", function: { name: "tuaPixelate", operation: "pixelate",
      inputs: ["uv", "amount"], output: "vec2" } },
    { id: "call", kind: "function_call", callee: 0, socket: { type: "vec2", input: true } },
    { id: "name", parent: 1, kind: "identifier", label: "tuaPixelate" },
    { id: "args", parent: 1, kind: "argument_list" },
    { id: "uv", parent: 3, kind: "identifier", label: "uv" },
    { id: "amount", parent: 3, kind: "number_literal", numeric: true, label: "4.0" },
  ];
  const operations = new Map([["pixelate", { title: "Pixelate", category: "Effect",
    inputs: [{ label: "UV" }, { label: "Amount" }], outputs: [{ label: "UV" }] }]]);
  const result = projectFlow({ nodes, operations, layout: { positions: {}, collapsed: [] } });
  const call = result.nodes.find(n => n.id === "call").data;
  assert.equal(call.family, "Effect");
  assert.equal(call.outputLabel, "UV");
  assert.deepEqual(call.ports.map(port => port.label), ["UV", "Amount"]);
});

test("unconnected values have independent revisions, validated fields and bounded positions", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  drafts.configure(["sin", "cos"].map(id => ({
    id, inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }],
  })));
  const place = { type: "place", operation: "sin", x: 52, y: -12 };
  const from = drafts.change(place);
  const other = drafts.change({ ...place, operation: "cos" });
  const original = { from, revision: 0, input: "angle" };
  assert.equal(drafts.get(original).values.angle, undefined);
  assert.throws(() => drafts.change({ ...place, operation: "arbitrary" }));
  assert.throws(() => drafts.change({ ...place, x: Infinity }));
  for (const value of ["nan", "1e999", "1+1", "0.1;discard", ""]) {
    assert.throws(() => drafts.change({ ...original, type: "editDraft", value }));
  }
  drafts.change({ ...original, type: "editDraft", value: "2" });
  assert.throws(() => drafts.get(original), /changed/);
  assert.equal(drafts.get({ from, revision: 1 }).values.angle, "2.0");
  assert.equal(drafts.get({ from: other, revision: 0 }).values.angle, undefined);
  drafts.change({ from, revision: 1, type: "discard" });
  assert.throws(() => drafts.get({ from, revision: 1 }));
});

test("draft RGB updates atomically and keeps HDR tokens and alpha", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  drafts.configure([{ id: "vec4Constant", inputs: [..."rgba"].map(id => ({ id, type: "float" })), outputs: [{ id: "out" }] }]);
  const from = drafts.change({ type: "place", operation: "vec4Constant", x: 0, y: 0 });
  const edit = { type: "editDraft", from };
  drafts.change({ ...edit, input: "r", revision: 0, value: "3.5000" });
  drafts.change({ ...edit, input: "a", revision: 1, value: "0.25" });
  assert.throws(() => drafts.change({ ...edit, revision: 2, rgb: ["1.0", "bad", null] }));
  drafts.change({ ...edit, revision: 2, rgb: [null, "0.625", "1"] });
  assert.deepEqual(drafts.get({ from, revision: 3 }).values, { r: "3.5000", g: "0.625", b: "1.0", a: "0.25" });
});

test("a pin follows range changes and refuses deleted, ambiguous or substituted calls", () => {
  const { trackRange, resolvePin } = require("../../src/shader-graph/webview/cards");
  const pin = { start: 12, end: 20, kind: "function_call", builtin: { title: "Sine" } };
  const next = trackRange(pin, [{ start: 2, end: 2, length: 4 }, { start: 16, end: 19, length: 5 }]);
  assert.deepEqual(next, { ...pin, start: 16, end: 26 });
  assert.equal(resolvePin(next, [pin, next]), next);
  assert.equal(resolvePin(pin, [pin, pin]), undefined);
  assert.equal(resolvePin(pin, [{ ...pin, builtin: { title: "Cosine" } }]), undefined);
  assert.equal(resolvePin(trackRange(pin, [{ start: 12, end: 20, length: 8 }]), [pin]), undefined);
});

test("Code Preview copies exact unsaved ranges and refuses a stale selection", async () => {
  const fs = require("node:fs");
  const vm = require("node:vm");
  const { createRequire } = require("node:module");
  const filename = require.resolve("../../src/shader-graph/index.js");
  const local = createRequire(filename);
  const copied = [];
  const vscode = {
    Range: class {
      constructor(line, start, endLine, end) { this.start = start; this.end = end; }
    },
    env: { clipboard: { writeText: async text => { copied.push(text); } } },
  };
  // Keep the test independent of the machine clipboard and language server.
  const Controller = vm.runInNewContext(fs.readFileSync(filename, "utf8") + "\nShaderGraphDocument", {
    module: {}, require: name => name === "vscode" ? vscode : ["./layout", "./parameters"].includes(name) ? {} : local(name),
  }, { filename });
  const source = "// 🌊\r\nreturn sin(0.625);\r\n#if 0\r\n// keep\r\n#endif\r\n";
  const panel = { webview: { postMessage() {} } };
  const controller = Object.assign(Object.create(Controller.prototype), {
    document: { version: 7, getText: range => range ? source.slice(range.start, range.end) : source },
    snapshot: { documentVersion: 7 },
    currentNodes: [{ id: "sin", range: {
      start: { line: 0, character: source.indexOf("sin") },
      end: { line: 0, character: source.indexOf(";") },
    } }],
    panels: new Map([[panel, {}]]),
  });
  const request = { type: "copySnippet", id: "sin", documentVersion: 7 };
  await controller.receive(panel, request);
  await controller.receive(panel, { type: "copyGLSL", documentVersion: 7 });
  const queued = [];
  const replies = [];
  const client = { sendRequest: (method, params) => {
    assert.equal(method, "tua/shaderGraph");
    assert.equal(params.previewChain.root.output, "out");
    return new Promise(resolve => queued.push(text => resolve({ documentVersion: 7, text })));
  } };
  const { Drafts } = require("../../src/shader-graph/drafts");
  Object.assign(controller, { drafts: new Drafts(), getClient: () => client, params: () => ({}),
    post: (_, message) => replies.push(message) });
  const tap = { type: "previewChain", documentVersion: 7, epoch: 0, from: "sin", output: "out" };
  const first = controller.receive(panel, { ...tap, request: 1 });
  const latest = controller.receive(panel, { ...tap, request: 2 });
  queued[1]("sin(0.625)");
  queued[0]("obsolete");
  await Promise.all([first, latest]);
  assert.deepEqual(replies.map(r => r.text), ["sin(0.625)"]);
  const copy = { type: "copyChain", request: 2, documentVersion: 7 };
  await controller.receive(panel, copy);
  controller.drafts.epoch++;
  await assert.rejects(controller.receive(panel, copy), /again/);
  controller.document.version++;
  await assert.rejects(controller.receive(panel, request), /changed/);
  assert.deepEqual(copied, ["sin(0.625)", source, "sin(0.625)"]);
});

test("draft chains are revision checked, acyclic and preserve fan-out in other drafts", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", title: "Sine", stage: "any",
    inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }] }]);
  const add = () => drafts.change({ type: "place", operation: "sin", x: 12, y: 20 });
  const a = add();
  const b = add();
  const c = add();
  const wire = (from, target) => drafts.wire({
    from, target, input: "angle", output: "out", documentVersion: 3, epoch: drafts.epoch,
  }, [{ id: "source", socket: { type: "float" } }]);
  wire(a, b);
  wire(a, c);
  assert.throws(() => wire(b, a), /cycle/);
  const request = { from: b, output: "out", documentVersion: 3, epoch: drafts.epoch };
  const plan = drafts.proposal(request);
  assert.deepEqual(plan.nodes.map(n => n.id), [b, a]);
  drafts.consume(plan);
  assert.deepEqual([...drafts.items.keys()], [a, c]);
  assert.throws(() => drafts.proposal(request), /changed/);
  wire("source", a);
  assert.throws(() => drafts.proposal({ ...request, epoch: drafts.epoch, from: c, documentVersion: 4 }), /stale/);
  drafts.change({ type: "discard", from: a, revision: 1 });
  assert.deepEqual(drafts.items.get(c).links, {});
});

test("port menu distinguishes shader stages, bool and numeric masks, and explicit bridges", () => {
  const { compatible, recipes } = require("../../src/shader-graph/webview/connections");
  const a = { node: { id: "out", op: {} }, port: { type: "vec4" }, stage: "pixel" };
  const b = { node: { id: "in", socket: { input: true } }, type: "vec4", stage: "vertex" };
  assert(!compatible(a, b));
  b.stage = "pixel";
  assert(compatible(a, b));
  assert(!compatible({ ...a, port: { type: "float" } }, { ...b, type: "bool" }));
  assert.deepEqual(recipes("Image", "vec4", "vertex"), []);
  assert.deepEqual(recipes("vec4", "vec4", "pixel").map(([id]) => id), ["mix", "multiply", "over"]);
  assert.deepEqual(recipes("float", "vec3", "pixel").map(([id]) => id), ["combine", "scale"]);
});

test("palette filters partition the catalog and keep reusable helpers with nodes", () => {
  const { paletteGroups, configure, accepts } = require("../../src/shader-graph/webview/palette");
  configure(mockTemplates().map(p => p.op));
  assert(accepts({ builtin: { title: "Texel", inputs: ["image", "uv"] } }, "sample:wave", []));
  const helpers = [["call:tuaGain", "tuaGain"]];
  const keys = filter => paletteGroups(helpers, filter).flatMap(([, rows]) => rows.map(([key]) => key));
  const nodes = keys("nodes");
  const effects = keys("effects");
  assert(nodes.includes("preview") && nodes.includes("call:tuaGain") && nodes.includes("sin"));
  assert(effects.includes("sample:posterize"));
  assert(effects.every(key => key.startsWith("sample:")));
  assert.deepEqual(keys("all"), [...nodes, ...effects]);
  assert.equal(new Set(keys("all")).size, keys("all").length);
});

test("fragment paste remaps internal IDs, rebinds uniforms and rejects invalid data atomically", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const { encode, paste } = require("../../src/shader-graph/fragments");
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", title: "Sine", stage: "any",
    inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }] }]);
  const add = x => drafts.change({ type: "place", operation: "sin", x, y: 4 });
  const a = add(0);
  const b = add(100);
  const nodes = [{ id: "uniform", uniform: { name: "time", type: "number", shadowed: [7] } }];
  const wire = (from, target) => drafts.wire({
    from, target, input: "angle", output: "out", documentVersion: 2, epoch: drafts.epoch,
  }, nodes);
  wire("uniform", a);
  wire(a, b);
  const items = [...drafts.items.values()].map(n => ({ id: n.id, ...n.position }));
  const text = encode(items, drafts, [], nodes, 2);
  const [x, y] = paste(text, drafts, [{ ...nodes[0], id: "new" }], 4, 5);
  assert.equal(drafts.items.get(x).position.x, 36);
  assert.equal(drafts.items.get(y).position.x, 136);
  assert.equal(drafts.items.get(y).links.angle.from, x);
  assert.deepEqual(drafts.items.get(x).links.angle, { from: "new", output: "out", documentVersion: 4 });
  const [c, d] = paste(text, drafts, nodes, 4, 7);
  assert.equal(drafts.items.get(c).links.angle.missing, "time");
  const proposal = () => drafts.proposal({ from: d, output: "out", epoch: drafts.epoch, documentVersion: 4 });
  assert.throws(proposal, /Reconnect time/);
  drafts.change({ type: "unwireDraft", from: c, revision: drafts.items.get(c).revision, input: "angle" });
  assert.equal(proposal().nodes.length, 2);
  const before = [drafts.items.size, drafts.next, drafts.epoch];
  for (const invalid of ["bad json", "x".repeat(65537), text.replace('"version":1', '"version":2'),
    text.replace('"from":0', '"from":1'), text.replace('"from":0', '"from":42'),
    text.replace('"sin"', '"not-an-op"'), text.replace('"values":{}', '"values":{"angle":"discard;"}'),
    text.replace('"angle":', '"__proto__":'), text.replace('"x":0', '"x":1e88')]) {
    assert.throws(() => paste(invalid, drafts, nodes, 4));
    assert.deepEqual([drafts.items.size, drafts.next, drafts.epoch], before);
  }
});

test("Cut confirms once and rolls back the text clipboard on rejected edits or stale selections", async () => {
  const { remove } = require("../../src/shader-graph/removal");
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", inputs: [], outputs: [{ id: "out" }] }]);
  const id = drafts.change({ type: "place", operation: "sin", x: 0, y: 0 });
  let contents = "prior";
  const clipboard = {
    readText: async () => contents,
    writeText: async text => { contents = text; },
  };
  const panel = {};
  const state = { selection: 5 };
  const client = { sendRequest: async () => ({ documentVersion: 7, oldText: "0.5", newText: "0.0" }) };
  let posted;
  const graph = {
    drafts, panels: new Map([[panel, state]]), document: { version: 7 },
    params: () => ({}), getClient: () => client,
    fragment: async () => "fragment",
    currentNodes: [{ id: "a", range: { start: { line: 0 } }, label: "0.5" }],
    post: (_, data) => { posted = data; },
    apply: async () => { throw Error("Edit rejected"); },
  };
  const start = () => remove(graph, panel, { type: "cut", items: [{ id: "a" }, { id }],
    documentVersion: 7, epoch: drafts.epoch, selection: state.selection }, clipboard);
  const confirm = () => remove(graph, panel, { type: "confirmRemoval", token: posted.token }, clipboard);
  await start();
  assert.equal(contents, "prior");
  await assert.rejects(confirm(), /rejected/);
  assert.equal(contents, "prior");
  assert(drafts.items.has(id));
  await assert.rejects(confirm(), /Preview/);
  await start();
  state.selection++;
  await assert.rejects(confirm(), /changed/);
  assert.equal(contents, "prior");
  assert(drafts.items.has(id));
  await start();
  clipboard.writeText = async () => { throw Error("Clipboard unavailable"); };
  await assert.rejects(confirm(), /Clipboard unavailable/);
  assert(drafts.items.has(id));
});

test("RGB preserves HDR, authored precision and alpha outside changed channels", () => {
  const { rgb, recolor, binding, textureBinding } = require("../../src/shader-graph/webview/values");
  const values = ["1.5000", "0.202", "0.00", "0.333333"];
  assert.equal(rgb(values), "#ff3400");
  assert.deepEqual(recolor(values, "#ff34ff"), [null, null, "1.0", null]);
  assert.equal(binding("tone", "vec4", values), 'shader:send("tone", { 1.5000, 0.202, 0.00, 0.333333 })');
  assert.equal(binding("enabled", "bool"), 'shader:send("enabled", true)');
  assert.equal(binding("mask", "float", [], "Mask · 0 or 1"), 'shader:send("mask", enabled and 1 or 0)');
  assert.equal(textureBinding("noise", 'art/a"b.png'), 'shader:send("noise", love.graphics.newImage("art/a\\"b.png"))');
});

test("only an exact preset helper supplies bounds and explicit reset values", () => {
  const { derive, checked } = require("../../src/shader-graph/webview/values");
  const preset = mockTemplates().find(p => p.name === "Opacity Fade");
  const read = sourceText => {
    const nodes = [
      { function: { name: preset.symbol, inputs: ["tex", "uv", "opacity"] }, start: 0, end: sourceText.length },
      { callee: 0 }, { parent: 1, kind: "argument_list" }, { parent: 2 }, { parent: 2 },
      { parent: 2, label: "0.600" },
    ];
    derive({ nodes, sourceText, values: [{ node: 5, parts: [5], ty: "float" }] });
    return nodes[5].recipe;
  };
  const recipe = read(preset.helper);
  assert.equal(recipe.reset, "0.45");
  assert.equal(checked("0.600", recipe), "0.600");
  assert.throws(() => checked("0.601", recipe));
  assert.throws(() => checked("1.01", recipe));
  assert.equal(read(preset.helper + " /* custom */"), undefined);
  assert.equal(checked("24.123456"), "24.123456");
});

test("helper boundaries stay scoped and consumers use the matching result handle", () => {
  const nodes = [
    { id: "def", kind: "function_definition", function: { name: "pair", helper: true, output: "float",
      inputs: ["v", "other"], ports: [{ name: "v", type: "float", role: "input" }, { name: "other", type: "float", role: "out" }] } },
    { id: "v", parent: 0, kind: "parameter_declaration", socket: { owner: 0 }, parameterIndex: 0 },
    { id: "return", parent: 0, kind: "return_statement" },
    { id: "read", parent: 2, kind: "identifier", parameterIndex: 0 },
    { id: "call", kind: "function_call", callee: 0, results: [{ label: "Return", type: "float" }, { label: "other", type: "float" }] },
    { id: "consumer", kind: "return_statement" },
    { id: "other", parent: 5, kind: "identifier", resultSource: [4, 1] },
  ];
  const project = scope => projectFlow({ nodes, scope, layout: { positions: {}, collapsed: [] } });
  const all = project();
  assert(!all.nodes.some(n => n.data.helperOwner != null));
  assert.deepEqual(all.nodes.find(n => n.id === "call").data.outputs.map(o => o.id), ["out", "result1"]);
  assert(all.edges.some(e => e.source === "call" && e.sourceHandle === "result1" && e.target === "consumer"));
  const focused = project(0);
  assert.deepEqual(focused.nodes.map(n => n.data.family), ["Subgraph input", "Subgraph output"]);
  assert.deepEqual(focused.edges.map(e => [e.source, e.target]), [["v", "return"]]);

  // Inside a helper the lexical binding still identifies the declaration
  // after a write, but only a proven resultSource may supply a call edge.
  nodes[4].parent = 0;
  nodes[5].parent = 0;
  nodes[6].socket = { binding: 4 };
  assert(project(0).edges.some(e => e.source === "call" && e.target === "consumer"));
  delete nodes[6].resultSource;
  assert(!project(0).edges.some(e => e.source === "call" && e.target === "consumer"));
});

test("connected split preserves the receiving row, typed XY input and editable broadcast value", () => {
  const graph = {
    layout: { positions: {}, collapsed: [] },
    nodes: [
      { id: "function", kind: "function_definition", function: { name: "effect" } },
      { id: "temporary", kind: "local_declaration", parent: 0 },
      { id: "vector", kind: "function_call", builtin: { title: "Vector 2", inputs: ["Value"] },
        socket: { type: "vec2", input: true }, parent: 1 },
      { id: "args", kind: "argument_list", parent: 2 },
      { id: "default", kind: "number_literal", label: "0.0", numeric: true, parent: 3 },
      { id: "cos", kind: "function_call", builtin: { title: "Cosine", inputs: ["Angle"] }, parent: 0 },
      { id: "inputs", kind: "argument_list", parent: 5 },
      { id: "read", kind: "field_expression", parent: 6, socket: { type: "float", input: true, flow: [2, "x"] } },
      { id: "base", kind: "identifier", label: "tuaWire1", socket: { binding: 2 }, parent: 7 },
      { id: "channel", kind: "field_identifier", label: "x", parent: 7 },
    ],
  };
  const { nodes, edges } = projectFlow(graph);
  const split = nodes.find(n => n.id === "vector");
  const cos = nodes.find(n => n.id === "cos");
  assert.equal(split.data.title, "Split Vec2");
  assert.equal(split.data.ports[0].type, "vec2");
  assert.equal(split.data.ports[0].scalar.label, "0.0");
  assert.equal(split.position.y, cos.position.y);
  assert.deepEqual(cos.data.ports[0].connection, { source: "Split Vec2", channel: "X" });
  assert(edges.some(e => e.source === "vector" && e.sourceHandle === "x" && e.target === "cos"));
  assert(!nodes.some(n => n.id === "temporary"));
  assert(projectFlow({ ...graph, syntax: true }).nodes.some(n => n.id === "temporary"));
  graph.nodes[1].diagnostics = ["test message"];
  assert(projectFlow(graph).nodes.some(n => n.id === "temporary"));
  delete graph.nodes[1].diagnostics;
  graph.nodes[8].socket.binding = null;
  assert(!projectFlow(graph).nodes.some(n => n.data.split));
});

test("Inspector placement avoids occupied input columns and aligns with the requested port", () => {
  const { inputPosition } = require("../../src/shader-graph/webview/projection");
  const target = { position: { x: 600, y: 200 }, data: { ports: [{ id: "amount", y: 88 }] } };
  const occupied = [364, 128].map(x => ({ position: { x, y: 210 }, width: 176, height: 100 }));
  assert.deepEqual(inputPosition(occupied, target, "amount", 136, true), { x: -108, y: 226 });
});

test("compact locals keep the typed In socket and put call results on the operation", () => {
  const nodes = [
    { id: "note", kind: "comment", label: "// keep" },
    { id: "stage", kind: "function_definition", function: { name: "effect" } },
    { id: "local", key: "y", kind: "local_declaration", parent: 1 },
    { id: "list", kind: "declarator_list", parent: 2 },
    { id: "decl", kind: "declarator", parent: 3 },
    { id: "type", kind: "type", label: "float", parent: 4 },
    { id: "spec", key: "spec", kind: "type_specifier", label: "float", parent: 5 },
    { id: "name", kind: "identifier", label: "y", parent: 4 },
    { id: "read", kind: "field_expression", label: "uv.y", parent: 4, socket: { type: "float", input: true } },
    { id: "return", kind: "return_statement", parent: 1 },
    { id: "color", kind: "identifier", label: "color", parent: 9, socket: { boundary: true, stage: "pixel" } },
  ];
  const layout = { positions: {}, collapsed: [] };
  const project = options => projectFlow({ nodes, layout, ...options });
  const compact = project();
  assert.deepEqual(compact.nodes.map(n => n.id), ["local", "read", "return", "color"]);
  const local = compact.nodes[0].data;
  assert.deepEqual([local.title, local.output, local.ports[0].label, local.ports[0].id], ["y", "float", "In", "read"]);
  assert.equal(compact.nodes[2].data.title, "Fragment Output");
  assert.deepEqual(compact.edges.map(e => [e.source, e.target]), [["read", "local"], ["color", "return"]]);
  assert.deepEqual(project({ syntax: true }).nodes.map(n => n.id), nodes.map(n => n.id));

  for (const detail of [{ diagnostics: ["bad type"] }, { macroInvocation: true }, { kind: "ERROR" }]) {
    const annotated = nodes.map(n => n.id === "spec" ? { ...n, ...detail } : n);
    assert(project({ nodes: annotated }).nodes.some(n => n.id === "spec"));
  }
  assert(project({ layout: { ...layout, positions: { spec: { x: 10, y: 5 } } } }).nodes.some(n => n.id === "spec"));
  assert.equal(project({ nodes: [nodes[0]] }).nodes[0].id, "note");

  nodes[8] = { id: "cos", kind: "function_call", parent: 4, builtin: { title: "Cosine", inputs: ["Angle"] } };
  nodes.push({ id: "args", kind: "argument_list", parent: 8 },
    { id: "value", kind: "number_literal", numeric: true, label: "0.5", parent: 11 });
  const call = project().nodes[0].data;
  assert.equal(call.title, "Cosine");
  assert.equal(call.resultLabel, "y · float");
  assert.equal(call.declaration, nodes[2]);
  assert.equal(call.ports[0].input, nodes[12]);
  assert(call.ports[0].inline);
  assert(project({ layout: { ...layout, positions: { y: { x: 10, y: 5 } } } }).nodes.some(n => n.id === "local"));
});

test("coordinate channels bypass only proven aliases and keep the consumer's exact input", () => {
  const { endpoints } = require("../../src/shader-graph/webview/connections");
  const nodes = [
    { id: "stage", kind: "function_definition", function: { name: "effect", ports: [{ name: "uv", type: "vec2" }] } },
    { id: "uv", key: "coords", kind: "parameter_declaration", parent: 0, parameterIndex: 0,
      socket: { owner: 0, type: "vec2", stage: "pixel" } },
    { id: "local", kind: "local_declaration", parent: 0 },
    { id: "decl", kind: "declarator", parent: 2 },
    { id: "type", kind: "type", label: "float", parent: 3 },
    { id: "name", kind: "identifier", label: "v", parent: 3 },
    { id: "field", kind: "field_expression", label: "uv.y", parent: 3, socket: { type: "float", input: true, flow: [1, "y"] } },
    { id: "cos", kind: "function_call", builtin: { title: "Cosine", inputs: ["Angle"] }, parent: 0 },
    { id: "args", kind: "argument_list", parent: 7 },
    { id: "read", kind: "identifier", label: "v", parent: 8, socket: { type: "float", input: true, binding: 6, flow: [6, "out"] } },
  ].map(node => ({ ...node, range: { start: { line: 0 } } }));
  const project = options => projectFlow({ nodes, layout: { collapsed: [], positions: {} }, ...options });
  const compact = project();
  const uv = compact.nodes.find(n => n.id === "uv");
  const { indexCards, findCards } = require("../../src/shader-graph/webview/find-index");
  const indexed = indexCards([uv.data], nodes, "");
  for (const query of ["v", "uv.y"]) {
    const [hit] = findCards(indexed, query);
    assert.equal(hit.id, "uv");
    assert.equal(hit.source.id, "local");
    assert.equal(hit.label, "uv.Y · v");
  }
  assert.deepEqual(uv.data.outputs.map(o => [o.id, o.type]), [["x", "float"], ["y", "float"], ["out", "vec2"]]);
  assert.deepEqual(compact.edges.filter(e => e.target === "cos").map(e => [e.source, e.sourceHandle, e.targetHandle]),
    [["uv", "y", "read"]]);
  const expanded = project({ expandedInputs: new Set(["coords"]) });
  const x = id => expanded.nodes.find(n => n.id === id).position.x;
  assert(x("uv") < x("local") && x("local") < x("cos"));
  assert(expanded.edges.some(e => e.source === "local" && e.targetHandle === "read"));
  const ports = endpoints(expanded.nodes.map(n => n.data));
  assert.equal(ports.outputs.get("local:out").node.id, "field");
  assert.equal(ports.inputs.get("field").node, nodes[6]);
  assert.equal(ports.inputs.get("read").node, nodes[9]);
  const pinned = project({ nodes: nodes.map(n => ({ ...n, key: n.id })),
    layout: { collapsed: [], positions: { local: { x: -10, y: 20 } } } });
  assert(pinned.edges.some(e => e.source === "local" && e.targetHandle === "read"));
  assert.equal(pinned.nodes.find(n => n.id === "local").data.outputSource.id, "field");
  assert.equal(project({ syntax: true }).nodes.length, nodes.length);
  const annotated = nodes.map(n => n.id === "field" ? { ...n, diagnostics: ["bad coordinate"] } : n);
  assert(project({ nodes: annotated }).nodes.some(n => n.id === "field"));
  const unproven = nodes.map(n => n.socket ? { ...n, socket: { ...n.socket, flow: undefined } } : n);
  assert(project({ nodes: unproven }).nodes.some(n => n.id === "read"));
});

test("LÖVE dimensions share one card while retaining each operand and channel", () => {
  const outputs = ["Width", "Height", "Size", "Raw"].map((label, i) => ({
    id: label.toLowerCase(), label, type: ["float", "float", "vec2", "vec4"][i],
  }));
  const op = { id: "screenSize", title: "Screen Size", love: { type: "vec4" }, inputs: [], outputs };
  const operations = new Map([[op.id, op]]);
  const nodes = [{ id: "effect", kind: "function_definition", function: { name: "effect" } }];
  for (const [name, channel] of [["w", "width"], ["h", "height"]]) {
    const i = nodes.length;
    nodes.push(
      { id: "local-" + name, kind: "local_declaration", parent: 0 },
      { id: "decl-" + name, kind: "declarator", parent: i },
      { id: "type-" + name, kind: "type", label: "float", parent: i + 1 },
      { id: name, kind: "identifier", label: name, parent: i + 1 },
      { id: channel, kind: "field_expression", parent: i + 1,
        socket: { block: 0, type: "float", input: true, love: [op.id, channel] } },
    );
  }
  nodes.push(
    { id: "ratio", kind: "binary_expression", operator: "/", parent: 0 },
    { id: "a", kind: "identifier", label: "w", parent: 11, socket: { type: "float", input: true, flow: [5, "out"] } },
    { id: "b", kind: "identifier", label: "h", parent: 11, socket: { type: "float", input: true, flow: [10, "out"] } },
  );
  const graph = { operations, layout: { collapsed: [], positions: {} },
    nodes: nodes.map(n => ({ ...n, key: n.id, range: { start: { line: 0 } } })) };
  const compact = projectFlow(graph);
  assert.deepEqual(compact.nodes.filter(n => n.data.love).map(n => n.id), ["width"]);
  assert.deepEqual(compact.edges.filter(e => e.target === "ratio").map(e => [e.source, e.sourceHandle, e.targetHandle]),
    [["width", "width", "a"], ["width", "height", "b"]]);
  assert.deepEqual(compact.nodes.find(n => n.id === "ratio").data.ports.map(p => p.connection.channel), ["Width", "Height"]);
  assert.equal(projectFlow({ ...graph, syntax: true }).nodes.length, nodes.length);
});

test("Code Preview passes through exactly one live channel and never becomes a shader operation", () => {
  const { previewId, previewInput, previewPorts, previewEdges, tapSource } = require("../../src/shader-graph/webview/code-preview");
  const { endpoints, compatible } = require("../../src/shader-graph/webview/connections");
  const node = { id: "uv", start: 20, end: 27, range: { start: { line: 1 } }, kind: "parameter_declaration",
    socket: { stage: "pixel", type: "vec2" } };
  const outputs = [{ id: "x", type: "float" }, { id: "y", type: "float" }, { id: "out", type: "vec2" }];
  const index = endpoints([{ node, title: "Coordinates", outputs }]);
  const tap = { pin: node, output: "x", type: "float" };
  const src = tapSource(tap, [node], index);
  previewPorts(index, true, src);
  const alias = index.outputs.get(previewId + ":out");
  assert.equal(alias.node, node);
  assert.equal(alias.port.id, "x");
  assert(compatible(src, index.inputs.get(previewInput)));
  assert(!compatible(alias, index.inputs.get(previewInput)));
  const input = { node: { op: {}, id: "cos" }, type: "float", stage: "pixel" };
  assert(compatible(alias, input));
  assert(!compatible(alias, { ...input, type: "vec2" }));
  assert(!compatible(alias, { ...input, stage: "vertex" }));
  const edges = ["x", "y", "x"].map((sourceHandle, i) => ({ source: "uv", sourceHandle, targetHandle: "a" + i }));
  const paths = previewEdges(edges, src);
  assert.deepEqual(paths.map(e => e.source), [previewId, "uv", previewId, "uv"]);
  assert.equal(paths[3].sourceHandle, "x");
  assert.equal(paths[3].targetHandle, previewInput);
  assert.deepEqual(edges.map(e => e.source), ["uv", "uv", "uv"]);
  assert.equal(tapSource(tap, [{ ...node, start: 17 }], index), undefined);
  assert.equal(tapSource({ ...tap, type: "bool" }, [node], index), undefined);
  previewPorts(index, false);
  assert(!index.inputs.has(previewInput));
  assert(!index.outputs.has(previewId + ":out"));
});

test("a constant passed into an inline angle keeps its preview on the exact numeric input", () => {
  const { tapSource, previewEdges } = require("../../src/shader-graph/webview/code-preview");
  const { endpoints } = require("../../src/shader-graph/webview/connections");
  const number = { id: "value", start: 4, end: 7, numeric: true, socket: { type: "float", input: true } };
  const cosine = { id: "cos", range: { start: { line: 0 } } };
  const sockets = endpoints([{ node: cosine, ports: [{ id: "value", input: number, type: "float", inline: true }] }]);
  const tap = { pin: number, output: "out", type: "float" };
  const source = tapSource(tap, [cosine, number], sockets);
  assert.equal(source.node, number);
  const [wire] = previewEdges([], source);
  assert.equal(wire.target, "cos");
  assert.equal(wire.targetHandle, "value");
  assert.equal(tapSource({ ...tap, pin: { lost: true } }, [cosine, number], sockets), undefined);
});

test("automatically placed cards leave existing handles reachable without moving other nodes", () => {
  const { freePosition } = require("../../src/shader-graph/webview/projection");
  const items = [{ position: { x: 0, y: 0 }, width: 176, height: 110 }];
  const cursor = { x: 40, y: 20 };
  assert.deepEqual(freePosition(items, cursor, 176, 110), { x: 40, y: 134 });
  assert.deepEqual(items[0].position, { x: 0, y: 0 });
  assert.deepEqual(freePosition(items, { x: 350, y: 20 }, 336, 204), { x: 350, y: 20 });
});

test("palette insertion needs a writable wire of the same type and stage", () => {
  const { wireTarget } = require("../../src/shader-graph/webview/wire-drop");
  const edge = { source: "uv", sourceHandle: "x", target: "cos", targetHandle: "a" };
  const source = { port: { type: "float" }, stage: "pixel" };
  const input = { type: "float", stage: "pixel", node: { socket: { input: true } } };
  const sockets = { inputs: new Map([["a", input]]), outputs: new Map([["uv:x", source]]) };
  const sin = { stage: "any", wireInput: "angle", outputs: [{ type: "float" }] };
  assert.equal(wireTarget(edge, sockets, sin), source);
  assert.equal(wireTarget(edge, sockets, { ...sin, stage: "vertex" }), undefined);
  assert.equal(wireTarget(edge, sockets, { ...sin, wireInput: undefined }), undefined);
  assert.equal(wireTarget(edge, sockets, { ...sin, outputs: [{ type: "vec2" }] }), undefined);
  input.node.socket.input = false;
  assert.equal(wireTarget(edge, sockets, sin), undefined);
  input.node = { op: sin };
  assert.equal(wireTarget(edge, sockets, sin), source);
});

test("a draft wire insertion keeps the original channel and fails atomically on stale or invalid input", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  const sin = { id: "sin", stage: "any", wireInput: "angle",
    inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }] };
  drafts.configure([sin, { ...sin, id: "cos" }, { ...sin, id: "constant", wireInput: undefined }]);
  const nodes = [{ id: "uv", socket: { type: "vec2", stage: "pixel" } }];
  const target = drafts.change({ type: "place", operation: "cos", x: 20, y: 40 });
  drafts.wire({ from: "uv", output: "y", target, input: "angle", epoch: drafts.epoch, documentVersion: 3 }, nodes);
  const drop = { target, input: "angle", operation: "sin", epoch: drafts.epoch, documentVersion: 3, x: 10, y: 20 };
  for (const invalid of [{ epoch: 0 }, { documentVersion: 4 }, { operation: "constant" }, { x: Infinity }]) {
    assert.throws(() => drafts.insertWire({ ...drop, ...invalid }, nodes));
    assert.equal(drafts.items.size, 1);
    assert.equal(drafts.epoch, drop.epoch);
    assert.equal(drafts.items.get(target).links.angle.from, "uv");
  }
  const id = drafts.insertWire(drop, nodes);
  assert.deepEqual(drafts.items.get(id).links.angle, { from: "uv", output: "y", documentVersion: 3 });
  assert.deepEqual(drafts.items.get(target).links.angle, { from: id, output: "out" });
  assert.throws(() => drafts.insertWire(drop, nodes));
});

test("dropping Code Preview splits just the chosen branch without rewriting other consumers", () => {
  const { previewEdges, previewId } = require("../../src/shader-graph/webview/code-preview");
  const { wireTarget } = require("../../src/shader-graph/webview/wire-drop");
  const source = { owner: "uv", port: { id: "x", type: "float" } };
  const edges = ["a", "b", "c"].map((id, index) => ({
    id, source: "uv", sourceHandle: index < 2 ? "x" : "y", target: "node-" + id, targetHandle: id, className: "shared",
  }));
  const sockets = { inputs: new Map(), outputs: new Map([["uv:x", source]]) };
  assert.equal(wireTarget(edges[1], sockets), source);
  assert.equal(wireTarget(edges[2], sockets), undefined);
  assert.equal(wireTarget({ ...edges[0], className: "structure" }, sockets), undefined);
  assert.equal(wireTarget({ ...edges[0], targetHandle: "body" }, sockets), undefined);
  const result = previewEdges(edges, source, [], "b");
  assert.deepEqual(result.map(e => [e.source, e.sourceHandle, e.target]), [
    ["uv", "x", "node-a"], [previewId, "out", "node-b"], ["uv", "y", "node-c"], ["uv", "x", previewId],
  ]);
  assert.equal(result[1].targetHandle, "b");
  assert.equal(wireTarget(result.at(-1), sockets), undefined);
  assert.equal(result[0], edges[0]);
  assert.equal(result[2], edges[2]);
  assert.equal(edges[1].source, "uv");
  assert.equal(previewEdges(edges, undefined), edges);
});

function dragFixture() {
  const classes = () => {
    const names = new Set();
    return { add: name => names.add(name), remove: name => names.delete(name), contains: name => names.has(name) };
  };
  const group = { dataset: { id: "a" }, classList: classes() };
  const path = {
    matches: selector => selector === ".react-flow__edge-interaction",
    closest: selector => selector === ".react-flow__edge" ? group : null,
  };
  const ownerDocument = { defaultView: new EventTarget(), elementsFromPoint: () => [path] };
  const graph = { ownerDocument, contains: el => el === path, classList: classes() };
  const state = {
    version: 1, epoch: 1, edges: new Map([["a", { id: "a", source: "uv", sourceHandle: "x" }]]),
    sockets: { inputs: new Map(), outputs: new Map([["uv:x", { owner: "uv" }]]) },
  };
  return { graph, state, group, ownerDocument };
}

test("wire feedback names the operation, recipient port and kind of change", () => {
  const { describeDrop } = require("../../src/shader-graph/webview/wire-feedback");
  const target = { title: "Cosine", ports: [{ id: "a", label: "Angle" }], node: { range: { start: { line: 13 } } } };
  const hit = { edge: { targetHandle: "a" }, source: { port: { type: "float" } } };
  const operation = { title: "Sine" };
  assert.deepEqual(describeDrop({ ...hit, operation, paletteName: "Sine" }, target),
    ["Insert Sine → Cosine · Angle", "GLSL · float · L14"]);
  assert.deepEqual(describeDrop({ ...hit, operation: { helperIndex: 0 }, paletteName: "signalA" }, target),
    ["Insert signalA → Cosine · Angle", "GLSL · float · L14"]);
  assert.equal(describeDrop({ ...hit, operation: { ...operation, authored: true } }, target)[0], "Move Sine → Cosine · Angle");
  assert.equal(describeDrop(hit, target)[0], "Inspect only → Cosine · Angle");
  const input = { node: { range: { start: { line: 15 } } } };
  assert.equal(describeDrop({ ...hit, input, operation, paletteName: "Sine" }, target)[1], "GLSL · float · L16");
  assert.equal(describeDrop({ ...hit, operation: { authored: true }, moveOnly: true }, target)[0], "Keep connections");
  const draft = { node: { label: "Add", op: { inputs: [{ id: "b", label: "B" }] } } };
  assert.deepEqual(describeDrop({ ...hit, operation, paletteName: "Sine", edge: { target: "d", targetHandle: "d:b" } }, draft),
    ["Insert Sine → Add · B", "Draft · float"]);
});

test("Alt toggles move only on a stationary wire, including the final mouse up", () => {
  const { wireDrop } = require("../../src/shader-graph/webview/wire-drop");
  const { graph, state, group, ownerDocument } = dragFixture();
  const key = type => ownerDocument.defaultView.dispatchEvent(Object.assign(new Event(type), { key: "Alt" }));
  const inserted = [];
  let shown;
  const drag = wireDrop(graph, () => state, hit => inserted.push(hit.edge.id), hit => { shown = hit; });
  const event = { clientX: 9, clientY: 13 };
  drag.begin();
  drag.move(event);
  key("keydown");
  assert(shown.moveOnly);
  assert(!group.classList.contains("wire-drop-target"));
  assert.equal(drag.finish(event), "move", "never insert when move only was last displayed");
  assert.equal(shown, undefined);
  key("keyup");
  drag.begin();
  drag.move(event);
  assert.equal(drag.finish({ ...event, altKey: true }), "move");
  drag.begin();
  drag.move({ ...event, altKey: true });
  key("keyup");
  assert(!shown.moveOnly);
  assert(group.classList.contains("wire-drop-target"));
  assert.equal(drag.finish(event), "inserted");
  assert.deepEqual(inserted, ["a"]);
  assert.equal(shown, undefined);
});

test("releasing over a different branch or a reused handle never inserts an unseen edit", () => {
  const { wireDrop } = require("../../src/shader-graph/webview/wire-drop");
  const { graph, state, group } = dragFixture();
  const drag = wireDrop(graph, () => state, () => assert.fail("inserted unseen branch"));
  const event = { clientX: 8, clientY: 14 };
  drag.begin();
  drag.move(event);
  state.edges.set("b", { ...state.edges.get("a"), id: "b", target: "other" });
  group.dataset.id = "b";
  assert.equal(drag.finish(event), "canceled");
  drag.begin();
  drag.move(event);
  state.edges.set("b", { ...state.edges.get("b"), targetHandle: "second" });
  assert.equal(drag.finish(event), "canceled");
  assert(!group.classList.contains("wire-drop-target"));
});

test("a canceled or stale preview drag clears the highlight and cannot insert a tap", () => {
  const { wireDrop } = require("../../src/shader-graph/webview/wire-drop");
  const { graph, state, group, ownerDocument } = dragFixture();
  const drag = wireDrop(graph, () => ({ ...state }), () => assert.fail("stale insertion"));
  const event = { clientX: 8, clientY: 14 };
  for (const cancel of [
    () => state.version++,
    () => state.epoch++,
    () => ownerDocument.defaultView.dispatchEvent(new Event("blur")),
    () => ownerDocument.defaultView.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" })),
  ]) {
    drag.begin();
    assert(graph.classList.contains("nowheel"));
    drag.move(event);
    assert(group.classList.contains("wire-drop-target"));
    cancel();
    assert.equal(drag.finish(event), "canceled");
    assert(!group.classList.contains("wire-drop-target"));
    assert(!graph.classList.contains("dragging-wire-node"));
    assert(!graph.classList.contains("nowheel"));
  }
  drag.beginLayout();
  drag.move(event);
  assert.equal(drag.finish(event), "move");
  drag.beginLayout();
  ownerDocument.defaultView.dispatchEvent(new Event("blur"));
  assert.equal(drag.finish(event), "canceled");
  ownerDocument.elementsFromPoint = () => [];
  drag.begin();
  assert.equal(drag.finish(event), "move");
  assert.equal(drag.finish(event), "canceled", "late release cannot move the node again");
});

test("a movable shader card stays draggable without layout storage", () => {
  const graph = projectFlow({
    nodes: [{ id: "math", kind: "function_call", socket: { type: "float", input: true, moveInput: 1 } }],
    layout: { collapsed: [], positions: {} },
    canSaveLayout: false,
  });
  assert.equal(graph.nodes[0].draggable, true);
  assert.equal(graph.nodes[0].data.canPosition, false);
});

test("moving an authored operation excludes incident, draft and cross-scope wires", () => {
  const { wireTarget } = require("../../src/shader-graph/webview/wire-drop");
  const edge = { source: "uv", sourceHandle: "x", target: "cos", targetHandle: "arg" };
  const source = { port: { type: "float" }, stage: "pixel" };
  const socket = { input: true, owner: 2, block: 6, type: "float" };
  const dest = { type: "float", node: { socket } };
  const sockets = { inputs: new Map([["arg", dest]]), outputs: new Map([["uv:x", source]]) };
  const move = { movingId: "sin", authored: { ...socket, moveInput: 8 } };
  assert.equal(wireTarget(edge, sockets, move), source);
  for (const movingId of ["uv", "cos"]) {
    assert.equal(wireTarget(edge, sockets, { ...move, movingId }), undefined);
  }
  for (const invalid of [{ type: "vec2" }, { owner: 3 }, { block: 7 }, { input: false }]) {
    dest.node.socket = { ...socket, ...invalid };
    assert.equal(wireTarget(edge, sockets, move), undefined);
  }
  dest.node = { op: {} };
  assert.equal(wireTarget(edge, sockets, move), undefined);
});

test("canvas insertion reuses the draft, preserves settings, bypasses its prior wire and rejects cycles", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  const op = { id: "multiply", stage: "any", wireInput: "a",
    inputs: ["a", "b"].map(id => ({ id, type: "float" })), outputs: [{ id: "out", type: "float" }] };
  drafts.configure([op]);
  const place = () => drafts.change({ type: "place", operation: op.id, x: 0, y: 1 });
  const nodes = [{ id: "uv", socket: { type: "vec2", stage: "pixel" } }];
  const from = place();
  const left = place();
  const right = place();
  const card = drafts.items.get(from);
  const wire = (from, output, target, input) => drafts.wire({ from, output, target, input, documentVersion: 1, epoch: drafts.epoch }, nodes);
  drafts.change({ type: "editDraft", from, revision: 0, input: "b", value: "2.75" });
  wire("uv", "x", left, "a");
  wire("uv", "y", right, "a");
  const drop = target => ({ target, from, revision: card.revision, input: "a", operation: op.id,
    epoch: drafts.epoch, documentVersion: 1, x: 12, y: 34, output: "out" });
  const stale = drop(left);
  assert.equal(drafts.insertWire(stale, nodes), from);
  assert.throws(() => drafts.insertWire(stale, nodes));
  assert.throws(() => drafts.insertWire(drop(left), nodes));
  assert.throws(() => drafts.insertWire({ ...drop(right), revision: 0 }, nodes));
  assert.equal(drafts.insertWire(drop(right), nodes), from);
  assert.equal(drafts.items.size, 3);
  assert.equal(drafts.items.get(left).links.a.output, "x");
  assert.equal(drafts.items.get(right).links.a.from, from);
  assert.equal(card.links.a.output, "y");
  assert.equal(card.values.b, "2.75");
  const move = drafts.movement(drop());
  const chain = drafts.proposal(drop(), move);
  assert.equal(chain.insert, true);
  assert.deepEqual(chain.nodes[0].links, {});
  assert.equal(chain.nodes[0].values.b, "2.75");
  wire(left, "out", from, "b");
  const before = JSON.stringify([...drafts.items]);
  assert.throws(() => drafts.insertWire(drop(left), nodes));
  assert.equal(JSON.stringify([...drafts.items]), before);
});

test("Controls serialize component commits and never replay them over newer source", () => {
  const { controlEdits } = require("../../src/shader-graph/webview/control-edits");
  const messages = [];
  const warnings = [];
  const graph = {};
  function snapshot(documentVersion, x, y) {
    graph.documentVersion = documentVersion;
    graph.sourceText = "vec2(" + x + ", " + y + ")";
    const start = 7 + x.length;
    graph.nodes = [
      { id: "offset-" + documentVersion, control: { node: 0, ty: "vec2", parts: [1, 2] } },
      { start: 5, end: 5 + x.length },
      { start, end: start + y.length },
    ];
  }
  const edits = controlEdits(graph, (_, data) => messages.push(data), text => warnings.push(text));
  snapshot(3, "0.0", "0.0200");
  edits.set(graph.nodes[0], ["0.250", null]);
  edits.set(graph.nodes[0], [null, "0.26"]);
  assert.equal(messages.length, 1);
  assert.equal(edits.refresh(), false);
  snapshot(4, "0.250", "0.0200");
  assert.equal(edits.refresh(), true);
  assert.equal(messages.length, 2);
  assert.deepEqual(messages[1].parameter.values, [null, "0.26"]);
  assert.equal(messages[1].id, "offset-4");
  assert.equal(messages[1].documentVersion, 4);
  assert.equal(edits.failed(messages[0].request), false);
  snapshot(5, "0.250", "0.26");
  assert.equal(edits.refresh(), true);
  assert.equal(edits.pending, false);
  assert.equal(warnings.length, 0);

  edits.set(graph.nodes[0], ["0.8", null]);
  edits.set(graph.nodes[0], [null, "0.9"]);
  snapshot(6, "0.5", "0.26");
  assert.equal(edits.refresh(), false);
  assert.equal(messages.length, 3);
  assert.equal(edits.pending, false);
  assert.match(warnings[0], /shader changed/);
});

test("queued RGB picks resolve against confirmed tokens and preserve numeric precision and alpha", () => {
  const { controlEdits } = require("../../src/shader-graph/webview/control-edits");
  const graph = { documentVersion: 0 };
  const sent = [];
  const warnings = [];
  const edits = controlEdits(graph, (_, message) => sent.push(message), message => warnings.push(message));
  function snapshot(...tokens) {
    graph.documentVersion++;
    graph.sourceText = "vec4(" + tokens.join(", ") + ")";
    let start = 5;
    const parts = tokens.map(token => {
      const part = { start, end: start + token.length };
      start = part.end + 2;
      return part;
    });
    graph.nodes = [{ id: String(graph.documentVersion), control: {
      node: 0, ty: "vec4", parts: [1, 2, 3, 4], tokens,
    } }, ...parts];
  }
  snapshot("0.0", "0.0", "0.0", "0.7500");
  for (const pick of ["#ff0000", "#00ff00", "#00ff00", "#000000"]) {
    edits.setColor(graph.nodes[0], pick);
  }
  assert.equal(sent.length, 1);
  assert.deepEqual(sent[0].parameter.values, ["1.0", null, null, null]);
  snapshot("1.0", "0.0", "0.0", "0.7500");
  edits.refresh();
  assert.deepEqual(sent[1].parameter.values, ["0.0", "1.0", null, null]);
  snapshot("0.0", "1.0", "0.0", "0.7500");
  edits.refresh();
  assert.deepEqual(sent[2].parameter.values, [null, "0.0", null, null]);
  snapshot("0.0", "0.0", "0.0", "0.7500");
  edits.refresh();
  assert.equal(sent.length, 3, "skip consecutive identical colors");
  assert.equal(edits.pending, false);
  assert.deepEqual(warnings, []);

  snapshot("1.2500", "0.40001", "0.0", "0.7500");
  edits.set(graph.nodes[0], [null, null, null, "0.8"]);
  edits.setColor(graph.nodes[0], "#ff66ff");
  snapshot("1.2500", "0.40001", "0.0", "0.8");
  edits.refresh();
  assert.deepEqual(sent[4].parameter.values, [null, null, "1.0", null]);
  edits.setColor(graph.nodes[0], "#000000");
  snapshot("1.2500", "0.40001", "0.2", "0.8");
  assert.equal(edits.refresh(), false);
  assert.equal(sent.length, 5, "external GLSL changes cancel queued picks");
  assert.match(warnings[0], /shader changed/);
});

test("a color splits one shared number and keeps a calculated alpha", () => {
  const { controlEdits } = require("../../src/shader-graph/webview/control-edits");
  const { laneKey, liveColor } = require("../../src/shader-graph/webview/values");
  const { controlGroups } = require("../../src/shader-graph/webview/control-groups");
  const sent = [];
  const start = (source, tokens, parts, nodes) => {
    const graph = { documentVersion: 1, sourceText: source, nodes: [{ id: "v", control: { node: 0, ty: "vec3", parts, tokens } }, ...nodes] };
    return { graph, edits: controlEdits(graph, (_, message) => sent.push(message), message => assert.fail(message)) };
  };
  const land = ({ graph, edits }, source) => {
    Object.assign(graph, { documentVersion: 2, sourceText: source });
    assert.equal(edits.refresh(), true);
  };
  const shared = start("vec3(1.0)", ["1.0", "1.0", "1.0"], [1, 1, 1], [{ start: 5, end: 8 }]);
  shared.edits.setColor(shared.graph.nodes[0], "#ff9900");
  assert.deepEqual(sent.at(-1).parameter.values, [null, "0.6", "0.0"]);
  land(shared, "vec3(1.0, 0.6, 0.0)");
  const gray = start("vec3(1.0)", ["1.0", "1.0", "1.0"], [1, 1, 1], [{ start: 5, end: 8 }]);
  gray.edits.setColor(gray.graph.nodes[0], "#666666");
  land(gray, "vec3(0.4)");
  const ink = start("vec4(0, 0, 0, shade)", ["0", "0", "0"], [1, 2, 3], [{ start: 5, end: 6 }, { start: 8, end: 9 }, { start: 11, end: 12 }]);
  ink.edits.setColor(ink.graph.nodes[0], "#ff0000");
  land(ink, "vec4(1.0, 0, 0, shade)");

  // A live pick reaches each channel of the shared number.
  assert.deepEqual([0, 1, 2].map(i => laneKey(["a", "a", "a"], i)), ["a", "a#1", "a#2"]);
  const live = new Map();
  liveColor({ tune() {}, adjust: (id, value) => live.set(id, value) }, { ids: ["a", "a", "a"], tokens: ["1.0", "1.0", "1.0"] }, { value: "#ff9900" });
  assert.deepEqual([...live], [["a", undefined], ["a#1", 0.6], ["a#2", 0]]);
  // The number already has a row in Controls, so the color adds none.
  const numbers = { range: { start: { line: 0 } }, label: "1.0" };
  const rows = controlGroups([
    { ...numbers, kind: "function_call", control: { ty: "vec3", tokens: ["1.0", "1.0", "1.0"], uses: [], color_only: true } },
    { ...numbers, kind: "number_literal", control: { ty: "float", tokens: ["1.0"], uses: [] } },
  ]).flatMap(group => group.rows);
  assert.deepEqual(rows.map(row => row.ty), ["float"]);
});

test("copy, duplicate and paste normalize one GLSL float suffix without mutating the source", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const { encode, paste } = require("../../src/shader-graph/fragments");
  const drafts = new Drafts();
  drafts.configure([{ id: "sin", stage: "any", inputs: [{ id: "angle", type: "float" }],
    outputs: [{ id: "out", type: "float" }] }]);
  const copy = angle => {
    const card = { id: "s", operation: "sin", values: { angle }, links: {} };
    const text = encode([{ id: "s", x: 0, y: 0 }], drafts, [card], [], 1);
    assert.equal(card.values.angle, angle);
    return text;
  };
  for (const value of ["0.5f", "0.5F", "-0.2", "1e-2", "1.2e-3F"]) {
    const text = copy(value);
    const [duplicate] = paste(text, drafts, [], 1);
    const [pasted] = paste(text, drafts, [], 2, null, { x: 12, y: 15 });
    for (const id of [duplicate, pasted]) {
      assert.equal(drafts.items.get(id).values.angle, value.replace(/[fF]$/, ""));
    }
  }
  for (const bad of ["0.5ff", "1f", "1e999f", "0x2f", "NaNF", null]) {
    assert.throws(() => copy(bad));
    assert.throws(() => paste(copy("0.5").replace('"0.5"', JSON.stringify(bad)), drafts, [], 1));
  }
});

test("layout keys survive sibling edits, undo and a new view while ambiguous cards stay automatic", () => {
  const { assignKeys, migrateKeys } = require("../../src/shader-graph/layout-keys");
  const { createHash } = require("node:crypto");
  const original = "float x = uv.x;";
  const project = (first, layout, duplicate = false) => {
    const source = first + "\nfloat b = cos(y);";
    const start = source.indexOf("float b");
    const nodes = [
      { kind: "statement_list", start: 0, end: source.length },
      { kind: "local_declaration", parent: 0, start, end: source.length },
      { kind: "function_call", parent: 1, start: source.indexOf("cos"), end: source.length - 1 },
    ];
    if (duplicate) nodes.push({ ...nodes[2] });
    const aliases = new Map();
    assignKeys(nodes, source, layout, aliases);
    migrateKeys(layout, aliases);
    return nodes[2].key;
  };
  let old = "";
  for (const [kind, text] of [["statement_list", original], ["local_declaration", "float b = cos(y);"], ["function_call", "cos(y)"]]) {
    old = createHash("sha256").update([old, kind, text].join("\0")).digest("hex");
  }
  const point = { x: 72, y: 16 };
  const layout = { positions: { [old]: point }, collapsed: [old] };
  const key = project(original, layout);
  assert(key);
  for (const first of ["float x=uv.x;", "float added = 0.0;\n" + original, original]) {
    const saved = JSON.parse(JSON.stringify(layout));
    const next = project(first, saved);
    assert.equal(next, key);
    assert.deepEqual(saved.positions[next], point);
    assert.deepEqual(saved.collapsed, [next]);
  }
  assert.equal(project(original, layout, true), undefined);
});

test("moving a wired Sine into GLSL preserves Cosine's UV.Y on the exact next snapshot only", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  for (const scenario of ["exact", "newer", "different range", "wrong type"]) {
    const drafts = new Drafts();
    drafts.configure(["sin", "cos"].map(id => ({ id, stage: "any", wireInput: "angle",
      inputs: [{ id: "angle", type: "float" }], outputs: [{ id: "out", type: "float" }] })));
    const place = operation => drafts.change({ type: "place", operation, x: 1, y: 1 });
    const sine = place("sin");
    const cosine = place("cos");
    const unrelated = place("cos");
    const uv = { id: "uv", kind: "parameter_declaration", start: 10, end: 17, socket: { type: "vec2" } };
    const wire = (from, output, target) => drafts.wire({ from, output, target, input: "angle",
      epoch: drafts.epoch, documentVersion: 7 }, [uv]);
    wire("uv", "y", sine);
    wire(sine, "out", cosine);
    wire("uv", "x", unrelated);
    const request = { from: sine, revision: 1, operation: "sin", epoch: drafts.epoch, output: "out", documentVersion: 7 };
    const move = drafts.movement(request);
    const chain = drafts.proposal(request, move);
    assert.throws(() => drafts.prepareBypass(move, [uv], 7, 12), /Disconnect/);
    const restore = drafts.prepareBypass(move, [uv], 7, 80);
    drafts.bypass(move);
    drafts.consume(chain);
    const version = scenario === "newer" ? 9 : 8;
    const next = { ...uv, id: "new-uv" };
    if (scenario === "different range") next.start = 11;
    if (scenario === "wrong type") next.socket = { type: "float" };
    restore([next], version);
    const connect = from => drafts.proposal({ from, output: "out", epoch: drafts.epoch, documentVersion: version });
    if (scenario === "exact") {
      assert.deepEqual(connect(cosine).nodes[0].links.angle, { from: "new-uv", output: "y" });
    } else assert.throws(() => connect(cosine), /stale/);
    assert.throws(() => connect(unrelated), /stale/);
  }
});

test("picker and controller reject indirect cycles and inherited stage conflicts before a drop", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const { endpoints, compatible } = require("../../src/shader-graph/webview/connections");
  const drafts = new Drafts();
  const ops = ["vertex", "pixel", "any"].map(stage => ({
    id: stage, stage, inputs: [{ id: "v", type: "vec4" }], outputs: [{ id: "out", type: "vec4" }],
  }));
  drafts.configure(ops);
  const place = operation => drafts.change({ type: "place", operation, x: 0, y: 0 });
  const vertex = place("vertex");
  const pixel = place("pixel");
  const normalize = place("any");
  const other = place("any");
  const wire = (from, target) => drafts.wire({ from, target, input: "v", output: "out",
    epoch: drafts.epoch, documentVersion: 1 }, []);
  const ports = () => endpoints([...drafts.items.values()].map(card => ({
    node: { ...card, op: drafts.catalog.get(card.operation) },
  })));
  wire(vertex, normalize);
  wire(normalize, other);
  const index = ports();
  const output = index.outputs.get(other + ":out");
  assert.equal(output.stage, "vertex");
  assert(!compatible(output, { node: { id: "fragment", socket: { input: true } }, type: "vec4", stage: "pixel" }));
  assert(!compatible(output, index.inputs.get(pixel + ":v")));
  assert(!compatible(output, index.inputs.get(normalize + ":v")));
  assert.throws(() => wire(other, normalize), /cycle/);
  assert.throws(() => wire(other, pixel), /stages/);
  assert(compatible(index.outputs.get(pixel + ":out"), index.inputs.get(normalize + ":v")));
  wire(pixel, normalize);
  assert.equal(ports().outputs.get(other + ":out").stage, "pixel");
});

test("a proven stage block shows its externs, and only in the function that uses them", () => {
  const nodes = [
    { id: "0", kind: "preproc_ifdef", label: "#ifdef VERTEX", start: 0, end: 90 },
    { id: "0.0", parent: 0, kind: "identifier", label: "VERTEX", start: 7, end: 13 },
    { id: "0.1", parent: 0, kind: "declaration", label: "extern number sway;", start: 14, end: 33,
      uniform: { name: "sway", type: "number", connectable: true, shadowed: [5], outside: [5] } },
    { id: "0.2", parent: 0, kind: "function_definition", label: "position", start: 34, end: 80,
      function: { name: "position", ports: [] } },
    { id: "0.2.0", parent: 3, kind: "identifier", label: "sway", start: 60, end: 64, uniformSource: 2 },
    { id: "1", kind: "function_definition", label: "effect", start: 100, end: 150,
      function: { name: "effect", ports: [] } },
  ];
  const ids = options => projectFlow({ nodes, layout: { collapsed: [], positions: {} }, documentVersion: 1, ...options })
    .nodes.map(item => item.data.node?.id);
  assert(ids({ scope: 3 }).includes("0.1"), "position() reads the extern");
  assert(!ids({ scope: 5 }).includes("0.1"), "effect() does not");
  assert(!ids({}).includes("0.0"), "the stage name is not a card");
  assert(ids({ syntax: true }).includes("0"), "Syntax keeps the block");
});

test("Shader Parameters follows declared names, stage scope, helper inputs and shadowed uniforms", () => {
  const { parameterRows } = require("../../src/shader-graph/webview/shader-parameters");
  const { paletteGroups, accepts } = require("../../src/shader-graph/webview/palette");
  const nodes = [
    { uniform: { name: "clock", type: "number", external: true, shadowed: [5], connectable: true } },
    { function: { name: "effect", ports: [{ name: "tint", type: "vec4" }] } },
    { kind: "parameter_declaration", parameterIndex: 0, socket: { stage: "pixel", owner: 1 } },
    { function: { name: "position", ports: [{ name: "matrix", type: "mat4" }] } },
    { kind: "parameter_declaration", parameterIndex: 0, socket: { stage: "vertex", owner: 3 } },
    { function: { name: "curve", ports: [{ name: "clock", type: "float" }, { name: "result", role: "out" }] } },
    { kind: "parameter_declaration", parameterIndex: 0, socket: { stage: "helper", owner: 5 } },
    { kind: "parameter_declaration", parameterIndex: 1, socket: { stage: "helper", owner: 5 } },
    { uniform: { name: "mask", type: "Image", external: false, shadowed: [] } },
    { kind: "parameter_declaration", parameterIndex: 0 },
  ].map((node, i) => ({ ...node, id: "n" + i, key: "key" + i }));
  const names = scope => parameterRows(nodes, scope).map(([, name]) => name);
  assert.deepEqual(names(), ["tint", "matrix", "clock", "mask"]);
  assert.deepEqual(names(1), ["tint", "clock"]);
  assert.deepEqual(names(3), ["matrix", "clock"]);
  assert.deepEqual(names(5), ["clock"]);
  assert.equal(parameterRows(nodes, 5)[0][0], "parameter:n6");
  const rows = parameterRows(nodes);
  assert.deepEqual(paletteGroups([], "nodes", rows)[0], ["Shader Parameters", rows]);
  assert(!paletteGroups([], "effects", rows).some(([name]) => name === "Shader Parameters"));
  assert(!accepts({ floatOwner: 1 }, rows[0][0], nodes));
  nodes[1].function.ports[0].name = "baseColor";
  nodes.push({ ...nodes[0], id: "duplicate", key: "other" });
  assert.deepEqual(names(), ["baseColor", "matrix", "mask"]);
  assert.deepEqual(parameterRows([]), []);
});

test("placing an unused input keeps one authored card, exact channels and stable positions", () => {
  const nodes = [
    { id: "clock", kind: "declaration", uniform: { name: "clock", type: "number", shadowed: [] } },
    { id: "effect", kind: "function_definition", function: { name: "effect",
      ports: [{ name: "color", type: "vec4" }, { name: "screen", type: "vec2" }] } },
    { id: "color", kind: "parameter_declaration", parent: 1, parameterIndex: 0,
      socket: { owner: 1, stage: "pixel", type: "vec4" } },
    { id: "screen", kind: "parameter_declaration", parent: 1, parameterIndex: 1,
      socket: { owner: 1, stage: "pixel", type: "vec2" } },
    { id: "return", kind: "return_statement", parent: 1 },
    { id: "read", kind: "identifier", parent: 4, socket: { boundary: true, stage: "pixel",
      type: "vec4", input: true, flow: [2, "out"] } },
  ].map(node => ({ ...node, key: node.id }));
  const show = (positions, scope) => projectFlow({ nodes, scope, layout: { positions, collapsed: [] } });
  const screen = { x: 20, y: -115 };
  assert(!show({}).nodes.some(node => node.id === "screen"));
  const point = show({ screen }).nodes.find(node => node.id === "screen").position;
  const graph = show({ screen, color: { x: -240, y: 80 }, clock: { x: 110, y: 155 } });
  assert.deepEqual(graph.nodes.find(node => node.id === "screen").position, point);
  const card = graph.nodes.find(node => node.id === "color");
  assert(card.draggable, "loose GLSL files allow session placement");
  assert.deepEqual(card.data.outputs.map(port => port.id), ["r", "g", "b", "a", "out"]);
  const receiver = { position: { x: 500, y: 100 }, data: {}, width: 176, height: 150 };
  const transient = projectFlow({ nodes, layout: { positions: {}, collapsed: [] },
    receivers: new Map([["color", receiver]]), draftNodes: [receiver] });
  const revealed = transient.nodes.find(n => n.id === "color");
  assert(revealed.position.x + revealed.width < receiver.position.x);
  assert.deepEqual(revealed.data.origin, card.data.origin, "manual drag offsets keep a stable reference");
  assert.equal(graph.nodes.filter(node => node.id === "color").length, 1);
  assert(!graph.nodes.some(node => node.id === "read"));
  assert(graph.edges.some(edge => edge.source === "color" && edge.sourceHandle === "out" && edge.targetHandle === "read"));
  assert(!show({}, 1).nodes.some(node => node.id === "clock"));
  assert(show({ clock: point }, 1).nodes.some(node => node.id === "clock"));
});

test("numeric suffixes distinguish authored input cards without guessing duplicate names", () => {
  const { assignKeys } = require("../../src/shader-graph/layout-keys");
  const { parameterRows } = require("../../src/shader-graph/webview/shader-parameters");
  const source = "vec2 uv0, vec2 uv1";
  const nodes = [
    { kind: "function_definition", start: 0, end: source.length, function: { name: "effect",
      ports: [{ name: "uv0", type: "vec2" }, { name: "uv1", type: "vec2" }] } },
    ...[0, 1].map(i => ({ id: String(i), parent: 0, kind: "parameter_declaration", start: 10 * i, end: 10 * i + 8,
      parameterIndex: i, socket: { owner: 0, stage: "pixel" } })),
  ];
  assignKeys(nodes, source);
  assert.deepEqual(parameterRows(nodes).map(([, name]) => name), ["uv0", "uv1"]);
  assert.notEqual(nodes[1].key, nodes[2].key);
  nodes.push({ ...nodes[1], id: "duplicate" });
  assignKeys(nodes, source);
  assert.deepEqual(parameterRows(nodes).map(([, name]) => name), ["uv1"]);
});

test("palette drops resolve hidden declarations by ID, normalize number and respect scope and stage", () => {
  const { paletteSource, inputChoices } = require("../../src/shader-graph/webview/palette-inputs");
  const nodes = [
    { id: "time", uniform: { type: "number", connectable: true, shadowed: [4] } },
    { id: "uv", kind: "parameter_declaration", start: 2, end: 5,
      socket: { type: "vec2", stage: "pixel", owner: 1, block: 2, statement: 0 } },
  ];
  const parameter = id => paletteSource("parameter:" + id, { parameter: true }, undefined, nodes);
  const input = { type: "float", stage: "pixel", node: { id: "value", start: 16, end: 21,
    socket: { input: true, owner: 1, block: 2, statement: 3 } } };
  const ids = (source, target = input) => inputChoices(source, target).map(port => port.id);
  assert.deepEqual(ids(parameter("time")), ["out"]);
  assert.deepEqual(ids(parameter("uv")), ["x", "y"]);
  assert.deepEqual(ids(parameter("uv"), { ...input, type: "vec2" }), ["out"]);
  assert.deepEqual(ids(parameter("uv"), { ...input, stage: "vertex" }), []);
  assert.deepEqual(ids(parameter("uv"), { ...input, type: "Image" }), []);
  assert.deepEqual(ids(parameter("missing")), []);
  assert.deepEqual(ids(parameter("uv"), { preview: true }), ["out"]);
  input.node.socket.owner = 4;
  input.node.socket.block = 5;
  assert.deepEqual(ids(parameter("time")), []);
  assert.deepEqual(ids(parameter("uv")), []);
  const helper = paletteSource("call:curve", { helperIndex: 3, wireType: "float" });
  assert.deepEqual(ids(helper), ["out"]);
  assert.deepEqual(ids(paletteSource("call:curve", { helperIndex: 3, wireType: "float", outside: [4] })), [],
    "a helper inside one stage block is not offered in the other stage");
  input.node.socket.owner = 2;
  assert.deepEqual(ids(helper), []);
});

test("palette operations choose matching outputs, preserve connected operands and reject stale proposals", () => {
  const { paletteSource, inputChoices, operationDrop } = require("../../src/shader-graph/webview/palette-inputs");
  const { Drafts } = require("../../src/shader-graph/drafts");
  const size = { id: "screenSize", stage: "any", outputs: [
    { id: "width", type: "float" }, { id: "height", type: "float" }, { id: "size", type: "vec2" },
  ] };
  const source = paletteSource(size.id, undefined, size);
  const input = { id: "value", type: "float", stage: "pixel", node: { id: "value", socket: { input: true } } };
  assert.deepEqual(inputChoices(source, input).map(p => p.id), ["width", "height"]);
  assert.deepEqual(inputChoices(source, { ...input, type: "vec2" }), [size.outputs[2]]);
  const drafts = new Drafts();
  drafts.configure([size]);
  const request = operationDrop(size, size.outputs[1], input, drafts.epoch);
  const chain = drafts.proposal(request);
  assert.equal(chain.root.output, "height");
  assert.equal(chain.nodes[0].operation, size.id);
  assert.equal(drafts.items.size, 0);
  assert.equal(drafts.epoch, 0);
  assert.throws(() => drafts.proposal({ ...request, output: "bad" }), /valid palette output/);
  assert.throws(() => drafts.proposal({ ...request, epoch: -1 }), /changed/);
  const sin = { id: "sin", wireInput: "angle" };
  const drop = target => operationDrop(sin, { id: "out" }, target, 7, { x: 5, y: 8 });
  assert.deepEqual(drop(input), { type: "insertWire", text: "sin", id: "value", epoch: 7 });
  const draft = { node: { id: "draft-2", op: sin, links: {} }, port: { id: "angle" } };
  assert.deepEqual(drop(draft).attach, { target: "draft-2", input: "angle", output: "out" });
  draft.node.links.angle = { from: "time", output: "out" };
  assert.equal(drop(draft).type, "insertDraft");
  assert.equal(drop({ preview: true }).previewOutput, "out");
});

test("extern placement follows a local initializer when a later consumer moves it left", () => {
  const nodes = [
    { id: "time", kind: "declaration", uniform: { name: "time", type: "number", shadowed: [] } },
    { id: "stage", kind: "function_definition", function: { name: "effect" } },
    { id: "local", kind: "local_declaration", parent: 1 },
    { id: "decl", kind: "declarator", parent: 2 },
    { id: "type", kind: "type", label: "float", parent: 3 },
    { id: "name", kind: "identifier", label: "v", parent: 3 },
    { id: "sin", kind: "function_call", builtin: { title: "Sine", inputs: ["Angle"] }, parent: 3,
      socket: { type: "float", input: true } },
    { id: "args", kind: "argument_list", parent: 6 },
    { id: "clock", kind: "identifier", label: "time", uniformSource: 0, parent: 7 },
    { id: "return", kind: "return_statement", parent: 1 },
    { id: "vector", kind: "function_call", builtin: { title: "Vector 4", inputs: ["X"] }, parent: 9,
      socket: { type: "vec4", stage: "pixel", boundary: true } },
    { id: "components", kind: "argument_list", parent: 10 },
    { id: "read", kind: "identifier", label: "v", parent: 11, socket: { type: "float", input: true, flow: [6, "out"] } },
  ];
  const graph = projectFlow({ nodes, layout: { positions: {}, collapsed: [] } });
  const x = id => graph.nodes.find(node => node.id === id).position.x;
  assert(graph.edges.some(edge => edge.source === "sin" && edge.target === "vector"));
  assert(x("time") < x("sin") && x("sin") < x("vector"));
});

test("a local that holds a number is one editable card", () => {
  const nodes = [
    { id: "stage", kind: "function_definition", function: { name: "effect" } },
    { id: "local", kind: "local_declaration", key: "local", parent: 0 },
    { id: "decl", kind: "declarator", parent: 1 },
    { id: "type", kind: "type", label: "float", parent: 2 },
    { id: "name", kind: "identifier", label: "value", parent: 2 },
    { id: "number", kind: "number_literal", label: "0.5", numeric: true, parent: 2, socket: { type: "float", input: true, local: 4 } },
    { id: "return", kind: "return_statement", parent: 0 },
    { id: "sin", kind: "function_call", builtin: { title: "Sine", inputs: ["Angle"] }, parent: 6, socket: { type: "vec4", stage: "pixel", boundary: true } },
    { id: "args", kind: "argument_list", parent: 7 },
    { id: "read", kind: "identifier", label: "value", parent: 8, socket: { type: "float", input: true, flow: [5, "out"] } },
  ];
  const show = positions => projectFlow({ nodes, layout: { positions, collapsed: [] } });
  const graph = show({});
  assert(!graph.nodes.some(node => node.id === "local"));
  const { data } = graph.nodes.find(node => node.id === "number");
  assert.equal(data.resultName, "value");
  assert.deepEqual(data.ports.map(port => [port.id, port.type, port.inline]), [["number", "float", true]], "a wire can replace the number");
  assert(graph.edges.some(edge => edge.source === "number" && edge.target === "sin"));
  assert(show({ local: { x: 5, y: 5 } }).nodes.some(node => node.id === "local"), "a moved declaration keeps its card");
});

test("a vector names the components each argument fills", () => {
  const labels = (title, types) => {
    const nodes = [
      { id: "return", kind: "return_statement" },
      { id: "vector", kind: "function_call", parent: 0, builtin: { title, inputs: ["A", "B", "C"] }, socket: { type: "vec4" } },
      { id: "args", kind: "argument_list", parent: 1 },
      ...types.map((type, i) => ({ id: "in" + i, kind: "identifier", label: "v" + i, parent: 2, socket: { type, input: true } })),
    ];
    return projectFlow({ nodes, layout: { positions: {}, collapsed: [] } })
      .nodes.find(node => node.id === "vector").data.ports.map(port => port.label);
  };
  assert.deepEqual(labels("Vector 4", ["vec3", "float"]), ["XYZ", "W"]);
  assert.deepEqual(labels("Vector 4", ["vec2", "float", "float"]), ["XY", "Z", "W"]);
  assert.deepEqual(labels("Vector 3", ["float", "vec2"]), ["X", "YZ"]);
  assert.deepEqual(labels("Vector 4", [undefined, "float"]), ["A", "B"], "an unknown width keeps the plain names");
  assert.deepEqual(labels("Minimum", ["vec3", "float"]), ["A", "B"]);
});

test("value accents follow the principal card value and the exact channel on each wire", () => {
  const { cardType, operationType, wireType } = require("../../src/shader-graph/webview/value-types");
  const channels = [{ id: "x", type: "float" }, { id: "y", type: "float" }, { id: "out", type: "vec2" }];
  assert.equal(cardType({ node: { uniform: { type: "number" } } }), "float");
  assert.equal(cardType({ node: {}, outputSource: { socket: { type: "vec3" } } }), "vec3");
  assert.equal(cardType({ node: { op: { outputs: channels } } }), "vec2");
  assert.equal(cardType({ port: channels[0] }), "float");
  assert.equal(operationType({ inputs: [{ type: "vec4" }], outputs: [] }), "vec4");
  assert.equal(operationType({ outputs: channels.slice(0, 2) }), "float");
  assert.equal(operationType({ outputs: [channels[0], { id: "uv", type: "vec2" }] }), undefined);
  const sockets = {
    inputs: new Map([["color", { type: "vec4" }]]),
    outputs: new Map(channels.map(port => ["uv:" + port.id, { port }])),
  };
  assert.equal(wireType({ source: "uv", sourceHandle: "x" }, sockets), "float");
  assert.equal(wireType({ source: "uv" }, sockets), "vec2");
  assert.equal(wireType({ className: "structure", targetHandle: "color" }, sockets), "vec4");
  assert.equal(wireType({ className: "structure", source: "uv", targetHandle: "body" }, sockets), undefined);
});

test("loose wires offer only compatible receiving ports, preserving alternative inputs and stage constraints", () => {
  const { operationChoices } = require("../../src/shader-graph/webview/connections");
  const scalar = id => ({ type: "float", id });
  const op = { id: "subtract", stage: "any", inputs: [scalar("a"), scalar("b")], outputs: [scalar("out")] };
  const catalog = [
    op,
    { ...op, id: "constant", constant: true },
    { ...op, id: "boundary", outputs: [] },
    { ...op, id: "vertexOnly", stage: "vertex" },
    { ...op, id: "split", inputs: [{ type: "vec2", id: "xy" }] },
    { ...op, id: "sample", stage: "pixel", inputs: [{ type: "Image", id: "tex" }, { type: "vec2", id: "uv" }] },
  ];
  const choices = (type, stage, all = true) => operationChoices(catalog, false, { port: { type }, stage })
    .filter(choice => all || !choice.alternative)
    .map(({ op, port }) => op.id + "." + port.id);
  assert.deepEqual(choices("float", "pixel"), ["subtract.a", "subtract.b"]);
  assert.deepEqual(choices("float", "pixel", false), ["subtract.a"], "unfiltered picker stays compact");
  const search = operationChoices([op, { ...op, id: "divide" }], false, { port: scalar("x"), stage: "pixel" });
  assert.deepEqual(search.map(c => [c.op.id, c.port.id, c.alternative]), [
    ["subtract", "a", false], ["subtract", "b", true], ["divide", "a", false], ["divide", "b", true],
  ]);
  assert.deepEqual(choices("vec2", "pixel"), ["split.xy", "sample.uv"]);
  assert.deepEqual(choices("vec2", "vertex"), ["split.xy"]);
  assert.deepEqual(choices("Image", "pixel"), ["sample.tex"]);
  assert.deepEqual(choices("float", undefined), [], "a stale upstream stage offers no operations");
});

test("wire placement aligns the selected input with the release and clears occupied cards", () => {
  const { wirePosition } = require("../../src/shader-graph/webview/cards");
  const op = { inputs: [{ id: "x" }, { id: "y" }], outputs: [{ id: "out" }] };
  const drop = { x: 200, y: 180 };
  const position = (point, items = []) => wirePosition(items, point, op, op.inputs[1], { x: 0, y: 0 }, { x: 700, y: 400 });
  assert.deepEqual(position(drop), { x: 200, y: 92 });
  assert.deepEqual(position({ x: 690, y: 395 }), { x: 524, y: 264 });
  const moved = position(drop, [{ position: position(drop), width: 176, height: 136 }]);
  assert(Math.abs(moved.x - 200) >= 176 || Math.abs(moved.y - 92) >= 136);
  const corner = position({ x: 685, y: 15 }, [{ position: { x: 520, y: 12 }, width: 176, height: 120 }]);
  assert(corner.x >= 0 && corner.y >= 0 && corner.x + 176 <= 700 && corner.y + 136 <= 400);
});

test("Controls groups bindings by role and searches declaration names, types, components and lines", () => {
  const { controlGroups, filterGroups } = require("../../src/shader-graph/webview/control-groups");
  const nodes = [
    { kind: "function_definition", function: { name: "effect", inputs: ["color", "tex"], inputTypes: ["vec4", "Image"] } },
    { kind: "parameter_declaration", parameterIndex: 1, socket: { owner: 0 } },
    { kind: "declarator" },
    { parent: 2, kind: "type", label: "vec2" },
    { parent: 2, kind: "identifier", label: "offset" },
    { parent: 2, kind: "comment", label: "/* gain */" },
    { parent: 2, kind: "function_call", label: "vec2(0.01, 0.0200)",
      control: { ty: "vec2", tokens: ["0.01", "0.0200"], uses: [10] } },
    { uniform: { name: "clock", type: "number", external: true }, control: { ty: "float", tokens: [], uses: [11, 12] } },
    { uniform: { name: "maskMap", type: "Image" }, control: { ty: "Image", tokens: [], uses: [] } },
    { kind: "identifier", label: "tex", socket: { flow: [1, "out"] } },
    { kind: "identifier", label: "offset" },
    { kind: "identifier", label: "clock" },
    { kind: "identifier", label: "clock" },
    { kind: "identifier", label: "tex" },
  ].map((node, line) => ({ ...node, range: { start: { line } } }));
  const groups = controlGroups(nodes);
  const found = query => filterGroups(groups, query).flatMap(group => group.rows.map(row => [group.id, row.label, row.uses]));
  assert.deepEqual(found(" OffSET  L7 vec2 0.0200 "), [["defaults", "offset", [10]]]);
  assert.deepEqual(found("number extern"), [["runtime", "clock", [11, 12]]]);
  assert.deepEqual(found("texture"), [["textures", "tex", [9]], ["textures", "maskMap", []]]);
  assert.deepEqual(found("gain"), []);
  assert.deepEqual(filterGroups(controlGroups([]), ""), []);
});

test("Controls lists number macros by name and keeps whole numbers whole", () => {
  const { controlGroups, filterGroups } = require("../../src/shader-graph/webview/control-groups");
  const { checkedInt } = require("../../src/shader-graph/webview/values");
  const nodes = [
    { kind: "preproc_def", label: "#define STEPS 8" },
    { parent: 0, kind: "identifier", label: "STEPS" },
    { parent: 0, kind: "preproc_arg", label: "8", numeric: true, control: { ty: "int", tokens: ["8"], uses: [3] } },
    { kind: "identifier", label: "STEPS", constant: 0 },
  ].map((node, line) => ({ ...node, range: { start: { line } } }));
  assert.deepEqual(filterGroups(controlGroups(nodes), "define steps").map(g => [g.id, g.rows.map(r => [r.label, r.uses])]),
    [["macros", [["STEPS", [3]]]]]);
  assert.deepEqual([" 12 ", "-3", "0"].map(checkedInt), ["12", "-3", "0"]);
  for (const text of ["1.5", "08", "1e3", "", "9999999999", "a"]) assert.throws(() => checkedInt(text), /whole number/);
});

test("macros are one card each, with named inputs on every call", () => {
  const at = line => ({ range: { start: { line } }, start: line * 10, end: line * 10 + 5 });
  const type = { type: "float", input: true, owner: 8, block: 9, statement: 40, stage: "helper" };
  const nodes = [
    { id: "square", kind: "preproc_function_def", label: "#define SQUARE(v) ((v) * (v))", parameters: ["v"], ...at(0) },
    { id: "square.name", kind: "identifier", label: "SQUARE", parent: 0, ...at(0) },
    { id: "square.inputs", kind: "preproc_params", label: "(v)", parent: 0, ...at(0) },
    { id: "square.body", kind: "preproc_arg", label: "((v) * (v))", parent: 0, ...at(0) },
    { id: "middle", kind: "preproc_def", label: "#define MIDDLE vec2(0.5)", macroType: "vec2", ...at(1) },
    { id: "middle.name", kind: "identifier", label: "MIDDLE", parent: 4, ...at(1) },
    { id: "middle.body", kind: "preproc_arg", label: "vec2(0.5)", parent: 4, ...at(1) },
    { id: "call", kind: "function_call", label: "SQUARE(0.5)", macroInvocation: true, parameters: ["v"], socket: type, ...at(4) },
    { id: "call.name", kind: "identifier", label: "SQUARE", parent: 7, ...at(4) },
    { id: "call.args", kind: "argument_list", label: "(0.5)", parent: 7, ...at(4) },
    { id: "value", kind: "number_literal", label: "0.5", numeric: true, sealed: true, parent: 9, socket: { ...type, input: false }, ...at(4) },
  ];
  const cards = projectFlow({ nodes, layout: { positions: {}, collapsed: [] }, documentVersion: 1 }).nodes.map(node => node.data);
  assert.deepEqual(cards.map(card => [card.title, card.category, card.family, card.output]), [
    ["SQUARE", "Macro", "Macro · v", undefined],
    ["MIDDLE", "Macro", "Macro · vec2(0.5)", "vec2"],
    ["SQUARE", "Macro", undefined, undefined],
  ]);
  const [port] = cards[2].ports;
  assert.deepEqual([port.label, port.inline], ["v", true]);
  assert.match(port.reason, /SQUARE does not use v exactly once/);
});

test("a value macro connects wherever its #define applies", () => {
  const { endpoints, compatible } = require("../../src/shader-graph/webview/connections");
  const at = (start, end) => ({ start, end, range: { start: { line: 0 } } });
  const value = (id, stage, owner, start, extra) => ({ id, kind: "identifier", label: id, ...at(start, start + 2),
    socket: { type: "float", input: true, stage, owner, block: owner, statement: start }, ...extra });
  const nodes = [
    { id: "pi", kind: "preproc_def", macroType: "float", ...at(50, 60) },
    value("early", "helper", 9, 20),
    value("PI", "vertex", 10, 70, { constant: 0 }),
    value("same", "vertex", 10, 80),
    value("other", "pixel", 11, 90),
  ];
  const block = nodes.push({ id: "block", kind: "preproc_ifdef", label: "#ifdef VERTEX", ...at(40, 89) }) - 1;
  const match = (from, parent) => {
    nodes[0].parent = parent;
    const { inputs, outputs } = endpoints(nodes.slice(0, block).map((node, i) => ({ node, title: node.id, sourceIndex: i,
      ports: i ? [{ id: node.id, input: node, label: "In", type: "float" }] : [] })), nodes, 1);
    return nodes.filter(n => compatible(outputs.get(from + ":out"), inputs.get(n.id))).map(n => n.id);
  };
  assert.deepEqual(match("PI"), ["same", "other"], "never before the #define or onto itself");
  assert.deepEqual(match("pi"), ["PI", "same", "other"], "its definition is a source too");
  assert.deepEqual(match("PI", block), ["same"], "a stage block keeps its macro");
  nodes[0].label = "#define PI 3.14";
  nodes[block].label = "#ifdef WIDE";
  assert.deepEqual(match("PI", block), [], "a condition can leave the macro out");
  nodes[block].label = "#ifndef PI";
  assert.deepEqual(match("PI", block), ["same", "other"], "a guard around its own name never does");
});

test("Show uses distinguishes repeated identifiers on one line and clips snippets at line boundaries", () => {
  const { useContext } = require("../../src/shader-graph/webview/control-groups");
  const source = "// gain\r\n  /* 🌊 */ gain + gain;\r\nnext();";
  const snippet = start => useContext(source, { start, end: start + 4 });
  assert.deepEqual(snippet(source.indexOf("gain +")), { before: "/* 🌊 */ ", value: "gain", after: " + gain;" });
  assert.deepEqual(snippet(source.lastIndexOf("gain")), { before: "/* 🌊 */ gain + ", value: "gain", after: ";" });
});

test("selection traces both directions without following siblings at a fork or merge", () => {
  const { traceConnections } = require("../../src/shader-graph/webview/trace");
  const nodes = ["uv", "sin", "cos", "sum", "emit", "color"].map(id => ({
    id, selected: id === "sin", data: { title: id },
  }));
  const edges = [["uv", "sin"], ["uv", "cos"], ["sin", "sum"], ["cos", "sum"], ["sum", "emit"], ["color", "emit"]]
    .map(([source, target]) => ({ source, target, id: source + target, domAttributes: { "data-glsl": "float" } }));
  const graph = { nodes, edges };
  const { model, direct } = traceConnections(graph);
  assert.deepEqual(direct.map(edge => edge.id), ["sinsum", "uvsin"]);
  assert.deepEqual(model.edges.map(edge => edge.domAttributes["data-trace"]),
    ["upstream", "other", "downstream", "other", "downstream", "other"]);
  assert.deepEqual(model.nodes.map(node => node.domAttributes?.["data-trace"]),
    ["upstream", undefined, undefined, "downstream", "downstream", undefined]);
  assert(model.edges.every(edge => edge.domAttributes["data-glsl"] === "float"));
  assert(edges.every(edge => !edge.domAttributes["data-trace"]));
  assert.equal(traceConnections(graph, { ...edges[0], source: "gone" }).active, undefined);
  nodes[1].selected = false;
  assert.equal(traceConnections(graph).model, graph);
  nodes[1].selected = nodes[2].selected = true;
  assert.equal(traceConnections(graph).model, graph);
});

test("stepping follows exactly one socket through a preview and draft without mutating the graph", () => {
  const { traceConnections } = require("../../src/shader-graph/webview/trace");
  const nodes = [
    { id: "uv", selected: true, data: { title: "uv", outputs: [{ id: "x", label: "X" }, { id: "y", label: "Y" }] } },
    { id: "preview", data: {} },
    { id: "d", data: { node: { label: "Sine", op: { inputs: [{ id: "angle", label: "Angle" }] } } } },
  ];
  const edges = [
    { id: "tap", source: "uv", sourceHandle: "x", target: "preview" },
    { id: "pass", source: "preview", target: "d", targetHandle: "d:angle" },
    { id: "other", source: "uv", sourceHandle: "y", target: "d", targetHandle: "d:angle" },
    { id: "hidden", source: "uv", target: "missing" },
  ];
  const graph = { nodes, edges };
  const result = traceConnections(graph, edges[0]);
  assert.equal(result.label, "uv.X → Code Preview");
  assert.equal(result.direct.length, 2);
  assert.deepEqual(result.model.edges.map(edge => edge.domAttributes["data-trace"]),
    ["downstream", "downstream", "other", "other"]);
  assert.equal(traceConnections(graph, edges[2]).label, "uv.Y → Sine · Angle");
  nodes[0].selected = false;
  nodes[2].selected = true;
  assert.deepEqual(traceConnections(graph, edges[1]).model.edges.map(edge => edge.domAttributes["data-trace"]),
    ["upstream", "upstream", "other", "other"]);
  assert.equal(nodes[0].domAttributes, undefined);
});

test("isolating a single UV use excludes parallel wires, siblings and hidden errors without changing the graph", () => {
  const { isolateBranch } = require("../../src/shader-graph/webview/trace");
  const nodes = ["uv", "sin", "cos", "abs", "color"].map(id => ({
    id, position: { x: 20, y: 30 }, data: { node: { diagnostics: id === "cos" ? [{}, {}] : [] } },
  }));
  const edges = [["uv", "sin"], ["uv", "cos"], ["uv", "abs"], ["sin", "color"], ["uv", "color"]]
    .map(([source, target], index) => ({ id: String(index), source, target, sourceHandle: "x" }));
  const model = { nodes, edges };
  const original = structuredClone(model);
  const isolated = isolateBranch(model, { root: "uv", branch: edges[0] });
  assert.deepEqual(isolated.model.nodes.map(n => n.id), ["uv", "sin", "color"]);
  assert.deepEqual(isolated.model.edges, [edges[0], edges[3]]);
  assert.deepEqual(isolated.hidden, { cards: 2, wires: 3, diagnostics: 2 });
  assert.equal(isolateBranch(model, { root: "uv", branch: { ...edges[0], sourceHandle: "y" } }), undefined);
  assert.equal(isolateBranch(model, { root: "stale" }), undefined);
  assert.deepEqual(model, original);
});

test("trace traversal terminates on cyclic and deep projections", () => {
  const { traceConnections } = require("../../src/shader-graph/webview/trace");
  const nodes = Array.from({ length: 10000 }, (_, i) => ({ id: String(i), selected: i === 0 }));
  const edges = nodes.map(({ id }, i) => ({ id, source: id, target: nodes[(i + 1) % nodes.length].id }));
  const { model } = traceConnections({ nodes, edges });
  assert(model.edges.every(edge => edge.domAttributes["data-trace"] === "downstream"));
  assert.equal(model.nodes[0].domAttributes, undefined);
});

test("framing follows the stepped path, a specific wire or an explicit group without changing selection", () => {
  const { traceConnections, frameIds } = require("../../src/shader-graph/webview/trace");
  const nodes = ["uv", "sine", "cosine", "sum", "extra", "pixel", "loose"]
    .map(id => ({ id, data: { title: id }, selected: id === "uv" }));
  const edges = [["uv", "sine"], ["uv", "cosine"], ["sine", "sum"], ["extra", "sum"], ["sum", "pixel"]]
    .map(([source, target]) => ({ source, target, id: source + target, targetHandle: target + ":" + source }));
  const model = { nodes, edges };
  // Several syntax wires can land on the same grouped body handle.
  edges[2].targetHandle = edges[3].targetHandle = "body";
  const frame = branch => frameIds(traceConnections(model, branch));
  assert.deepEqual(frame(), ["uv", "sine", "cosine", "sum", "pixel"]);
  assert.deepEqual(frame(edges[0]), ["uv", "sine", "sum", "pixel"]);
  assert.deepEqual(frame(edges[1]), ["uv", "cosine"]);
  nodes[1].selected = true;
  assert.deepEqual(frame(), ["uv", "sine"]);
  nodes[0].selected = nodes[1].selected = false;
  assert.deepEqual(frame(), []);
  const trace = traceConnections(model);
  assert.deepEqual(frameIds(trace, { selectedWire: edges[2] }).sort(), ["pixel", "sine", "sum", "uv"]);
  assert.deepEqual(frameIds(trace, { selectedWire: edges[0] }).sort(), ["pixel", "sine", "sum", "uv"]);
  assert.deepEqual(frameIds(trace, { selectedWire: edges[3] }).sort(), ["extra", "pixel", "sum"]);
  assert.deepEqual(frameIds(trace, { selectedWire: { ...edges[3], source: "gone" } }), []);
  nodes.at(-1).selected = true;
  assert.deepEqual(frame(), ["loose"]);
});

test("Code Preview frames only its routed use or current pin, independent of the selected card", () => {
  const { traceConnections, frameIds } = require("../../src/shader-graph/webview/trace");
  const { previewId, previewEdges } = require("../../src/shader-graph/webview/code-preview");
  const data = { canFrame: true, connected: true, target: { id: "uv" } };
  const nodes = ["uv", "sine", "cosine", "output"].map(id => ({ id, data: { title: id }, selected: id === "sine" }));
  nodes.push({ id: previewId, type: "code", data });
  const edges = [
    { id: "a", source: "uv", sourceHandle: "x", target: "sine" },
    { id: "b", source: "uv", sourceHandle: "x", target: "cosine" },
    { id: "c", source: "cosine", target: "output" },
  ];
  const routed = previewEdges(edges, { owner: "uv", port: { id: "x", type: "float" } }, nodes, "b");
  const preview = trace => frameIds(trace, { preview: true }).sort();
  const trace = traceConnections({ nodes, edges: routed });
  assert.deepEqual(preview(trace), [previewId, "cosine", "output", "uv"]);
  assert.deepEqual(frameIds(trace), ["uv", "sine"]);
  data.connected = false;
  data.target = { id: "cosine" };
  assert.deepEqual(preview(traceConnections({ nodes, edges })), [previewId, "cosine", "output", "uv"]);
  data.target = { id: "sine" };
  assert.deepEqual(preview(traceConnections({ nodes, edges })), [previewId, "sine", "uv"]);
  data.canFrame = false;
  assert.deepEqual(preview(traceConnections({ nodes, edges })), []);
  assert.deepEqual(nodes.filter(n => n.selected).map(n => n.id), ["sine"]);
});

test("inline commits follow the same syntax path after an exact acknowledgement only", () => {
  const { controlEdits } = require("../../src/shader-graph/webview/control-edits");
  const sent = [];
  const graph = {};
  function snapshot(documentVersion, x, y) {
    graph.documentVersion = documentVersion;
    graph.sourceText = "vec2(" + x + ", " + y + ")";
    graph.nodes = [
      { id: "0.1", numeric: true, start: 5, end: 5 + x.length },
      { id: "0.2", numeric: true, start: 7 + x.length, end: 7 + x.length + y.length },
    ];
    if (x.startsWith("-")) graph.nodes.splice(1, 0, { id: "0.1.0" });
  }
  const edits = controlEdits(graph, (type, data) => sent.push({ type, ...data }), () => {});
  snapshot(1, "0.1", "0.2");
  edits.replace("0.1", "-0.41");
  edits.replace("0.2", "0.42");
  assert.equal(sent.length, 1);
  snapshot(2, "-0.41", "0.2");
  assert(edits.refresh());
  assert.deepEqual(sent.map(m => [m.type, m.id, m.text, m.documentVersion]),
    [["replace", "0.1", "-0.41", 1], ["replace", "0.2", "0.42", 2]]);
  snapshot(3, "-0.41", "0.42");
  assert(edits.refresh());
  edits.replace("0.1", "0.51");
  edits.replace("0.2", "0.52");
  snapshot(4, "0.51", "0.9");
  assert(!edits.refresh());
  assert.match(edits.conflict, /shader changed/);
  assert(!edits.refresh());
  assert.match(edits.conflict, /shader changed/);
  snapshot(5, "0.51", "0.95");
  assert(!edits.refresh());
  assert.equal(edits.conflict, undefined, "an older conflict cannot mask a new version's diagnostics");
  assert.equal(sent.length, 3);
  assert(!edits.pending);
});

test("a moving Add inherits the stage of its retained B input before highlight and insertion", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const { endpoints } = require("../../src/shader-graph/webview/connections");
  const { wireTarget } = require("../../src/shader-graph/webview/wire-drop");
  const drafts = new Drafts();
  const port = id => ({ id, type: "vec4" });
  const op = (id, stage, ...inputs) => ({ id, stage, inputs: inputs.map(port), outputs: [port("out")] });
  const add = { ...op("add", "any", "a", "b"), wireInput: "a" };
  drafts.configure([add, op("tint", "pixel"), op("position", "vertex"), op("wave", "vertex", "pos")]);
  const place = operation => drafts.change({ type: "place", operation, x: 0, y: 0 });
  const from = place("add");
  const target = place("wave");
  const position = place("position");
  const wire = (from, target, input) => drafts.wire({ from, target, input, output: "out",
    documentVersion: 1, epoch: drafts.epoch }, []);
  wire(position, target, "pos");
  wire(place("tint"), from, "b");
  const edge = { source: position, target, targetHandle: target + ":pos" };
  const hit = () => wireTarget(edge, endpoints([...drafts.items.values()].map(card => ({
    node: { ...card, op: drafts.catalog.get(card.operation) },
  })), [], 1), { ...add, movingId: from });
  const drop = () => drafts.insertWire({ operation: "add", from, target, input: "pos",
    epoch: drafts.epoch, revision: drafts.items.get(from).revision, documentVersion: 1, x: 15, y: 30 }, []);
  const before = JSON.stringify([...drafts.items]);
  const epoch = drafts.epoch;
  assert.equal(hit(), undefined);
  assert.throws(drop, /matching/);
  assert.equal(JSON.stringify([...drafts.items]), before);
  assert.equal(drafts.epoch, epoch);
  wire(position, from, "b");
  assert(hit());
  assert.equal(drop(), from);
  assert.equal(drafts.items.get(from).links.b.from, position);
  assert.equal(drafts.items.get(target).links.pos.from, from);
});

test("moving a draft restores each Screen Size channel only on an exact unambiguous snapshot", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const outputs = ["width", "height", "size", "raw"].map((id, i) => ({
    id, type: ["float", "float", "vec2", "vec4"][i],
  }));
  for (const { id, type } of outputs) {
    const drafts = new Drafts();
    const op = { id: "math", stage: "any", wireInput: "a",
      inputs: [{ id: "a", type }], outputs: [{ id: "out", type }] };
    drafts.configure([op, { id: "screenSize", outputs }]);
    const place = () => drafts.change({ type: "place", operation: op.id, x: 0, y: 0 });
    const from = place();
    const target = place();
    const node = { id: "screen", kind: "identifier", start: 5, end: 20,
      socket: { type: "vec4", stage: "pixel", love: ["screenSize", "raw"] } };
    const wire = (from, output, target) => drafts.wire({ from, output, target,
      input: "a", epoch: drafts.epoch, documentVersion: 4 }, [node]);
    wire(node.id, id, from);
    wire(from, "out", target);
    const move = drafts.movement({ from, operation: op.id, epoch: drafts.epoch, revision: 1, documentVersion: 4 });
    const restore = drafts.prepareBypass(move, [node], 4, 40);
    drafts.bypass(move);
    const link = drafts.items.get(target).links.a;
    const next = { ...node, id: "after" };
    restore([{ ...next, socket: { ...node.socket, love: ["screenSize", "width"] } }], 5);
    restore([next, { ...next, id: "duplicate" }], 5);
    assert.equal(link.documentVersion, 4);
    restore([next], 5);
    assert.deepEqual(link, { from: "after", output: id, documentVersion: 5 });
  }
});

test("arrows at a compact fork follow the stepped branch or return along the last hop", () => {
  const { neighbor } = require("../../src/shader-graph/webview/trace");
  const edges = [
    { id: "x", source: "uv", target: "signal" },
    { id: "y", source: "uv", target: "cos" },
    { id: "a", source: "signal", target: "output" },
    { id: "b", source: "cos", target: "output" },
  ];
  assert.equal(neighbor(edges, "cos", false), "uv");
  assert.equal(neighbor(edges, "cos", true), "output");
  assert.equal(neighbor(edges, "uv", true, undefined, "cos"), "cos");
  assert.equal(neighbor(edges, "uv", true, edges[0], "cos"), "signal");
  assert.equal(neighbor(edges, "output", false, edges[3], "signal"), "cos");
  assert.equal(neighbor(edges, "uv", false), undefined);
});

test("copy, paste and duplicate share the resolved UV declaration and preserve both channels", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const { encode, paste } = require("../../src/shader-graph/fragments");
  const drafts = new Drafts();
  drafts.configure(["sin", "cos"].map(id => ({ id, stage: "any", inputs: [{ id: "angle", type: "float" }],
    outputs: [{ id: "out", type: "float" }] })));
  const uv = { id: "uv", kind: "parameter_declaration", parameterIndex: 2, socket: { stage: "pixel", type: "vec2", owner: 7 } };
  const consumers = ["sin", "cos"].map((operation, i) => ({ id: operation, operation, values: {},
    links: { angle: { from: uv.id, output: i ? "y" : "x" } } }));
  const items = [uv, ...consumers].map(({ id }, i) => ({ id, x: i * 150, y: 0 }));
  const text = encode(items, drafts, consumers, [uv], 1);
  assert.equal(JSON.parse(text).cards.length, 2);
  assert.throws(() => encode(items.slice(0, 1), drafts, [], [uv], 1), /consumer/);
  for (const center of [undefined, { x: 350, y: 220 }]) {
    const renamed = { ...uv, id: "coords" };
    const ids = paste(text, drafts, [renamed], 2, 7, center);
    assert.deepEqual(ids.map(id => drafts.items.get(id).links.angle),
      ["x", "y"].map(output => ({ from: "coords", output, documentVersion: 2 })));
  }
  for (const [nodes, scope] of [[[uv], 4], [[uv, { ...uv, id: "other" }], null], [[], null]]) {
    const [id] = paste(text, drafts, nodes, 3, scope);
    assert.equal(drafts.items.get(id).links.angle.missing, "pixel_2");
  }
  assert.throws(() => paste(text.replace("pixel_2", "pixel_99"), drafts, [uv], 4));
});

test("inline and Controls accept only the exact negative literal separator", () => {
  const { controlEdits } = require("../../src/shader-graph/webview/control-edits");
  for (const prefix of ["uv.x-", "uv.x - ", "uv.x-/*keep*/"]) {
    for (const inline of [true, false]) {
      const node = { id: "n", numeric: true, start: prefix.length, end: prefix.length + 3,
        control: { node: 0, parts: [0], ty: "float" } };
      const graph = { documentVersion: 2, sourceText: prefix + "0.5", nodes: [node] };
      const edits = controlEdits(graph, () => {}, assert.fail);
      if (inline) edits.replace("n", "-0.7");
      else edits.set(node, ["-0.7"]);
      graph.documentVersion++;
      graph.sourceText = prefix + (prefix === "uv.x-" ? " " : "") + "-0.7";
      assert(edits.refresh());
      assert(!edits.pending);
      assert.equal(edits.conflict, undefined);
    }
  }
});

test("compact catalog calls fold only their resolved, unpinned out storage", () => {
  const nodes = [
    { id: "def", kind: "function_definition", function: { name: "tuaAlphaMask", operation: "alphaMask" } },
    { id: "other", kind: "local_declaration", label: "vec4 untouched;" },
    { id: "slot", key: "slot", kind: "local_declaration", label: "vec4 rgba;" },
    { id: "storage", parent: 2, kind: "declarator" },
    { id: "call", kind: "function_call", callee: 0, socket: { type: "float" },
      results: [{ label: "Mask", type: "float" }, { name: "rgba", label: "RGBA", type: "vec4", storage: 3 }] },
  ];
  const show = (syntax = false, positions = {}) =>
    projectFlow({ nodes, syntax, layout: { positions, collapsed: [] } }).nodes.map(n => n.id);
  assert.deepEqual(show(), ["other", "call"]);
  assert(show(true).includes("slot"));
  assert(show(false, { slot: { x: 20, y: 40 } }).includes("slot"));
  nodes[2].diagnostics = ["invalid declaration"];
  assert(show().includes("slot"));
  delete nodes[2].diagnostics;
  nodes[3].diagnostics = ["invalid name"];
  assert(show().includes("slot"));
  delete nodes[3].diagnostics;
  nodes[2].label = "vec4 rgba, keep;";
  assert(show().includes("slot"));
});

test("numeric vector drafts validate the whole tuple and round-trip copy without overwriting linked inputs", () => {
  const { Drafts, displayValue } = require("../../src/shader-graph/drafts");
  const { encode, paste } = require("../../src/shader-graph/fragments");
  const axis = { id: "axis", type: "vec3", default: "0.0 0.0 1.0", components: 3 };
  const drafts = new Drafts();
  drafts.configure([{ id: "rotation", stage: "any", inputs: [axis], outputs: [{ id: "out", type: "vec4" }] }]);
  const from = drafts.change({ type: "place", operation: "rotation", x: 0, y: 0 });
  const set = value => drafts.change({ type: "editDraft", from, revision: 0, input: "axis", value });
  assert.equal(displayValue(axis), "0 0 1");
  assert.equal(displayValue({ ...axis, default: "0.5" }), "0.5 0.5 0.5");
  for (const bad of ["1", "0,,1", "1 0 NaN", "1 0 1e999", "0 1 0);discard;("]) assert.throws(() => set(bad));
  set("-1, 0, 0.25");
  assert.throws(() => set("1 2 3"), /changed/);
  const text = encode([{ id: from, x: 1, y: 2 }], drafts, [], [], 1);
  const [copy] = paste(text, drafts, [], 1);
  const card = drafts.items.get(copy);
  assert.equal(card.values.axis, "-1.0 0.0 0.25");
  assert.throws(() => paste(text.replace("-1.0 0.0 0.25", "0.0 1.0"), drafts, [], 1));
  assert.equal(drafts.items.size, 2);
  card.links.axis = { from: "vector", output: "out" };
  assert.throws(() => drafts.change({ type: "editDraft", from: copy, revision: card.revision, input: "axis", value: "1 0 0" }));
});

test("a parenthesized vector calculation owns the whole value and both component wires", () => {
  const nodes = [
    { id: "stage", kind: "function_definition", function: { name: "effect" } },
    { id: "decl", kind: "local_declaration", parent: 0 },
    { id: "list", kind: "declarator", parent: 1 },
    { id: "type", kind: "type", label: "vec2", parent: 2 },
    { id: "name", kind: "identifier", label: "p", parent: 2 },
    { id: "init", kind: "parenthesized_expression", parent: 2, socket: { type: "vec2", input: true } },
    { id: "minus", kind: "binary_expression", parent: 5, operator: "-", socket: { type: "vec2", input: true } },
    { id: "consumer", kind: "return_statement", parent: 0 },
    ...["x", "y", "out"].map(channel => ({ id: channel, parent: 7,
      kind: channel === "out" ? "identifier" : "field_expression",
      socket: { type: channel === "out" ? "vec2" : "float", flow: [5, channel] } })),
  ];
  const graph = { nodes, layout: { positions: {}, collapsed: [] } };
  const compact = projectFlow(graph);
  const op = compact.nodes.find(n => n.id === "minus").data;
  assert.equal(op.resultLabel, "p · vec2");
  assert.equal(op.resultType, "vec2");
  assert.equal(op.outputSource.id, "init");
  assert.deepEqual(compact.edges.filter(e => e.source === "minus" && e.target === "consumer").map(e => e.sourceHandle || "out"), ["x", "y", "out"]);
  assert(!compact.nodes.some(n => ["x", "y", "out", "decl"].includes(n.id)));
  assert(projectFlow({ ...graph, syntax: true }).nodes.some(n => n.id === "decl"));
  delete nodes[8].socket.flow;
  assert(projectFlow(graph).nodes.some(n => n.id === "x"));
});

test("draft vector components are typed connections and do not change the operation signature", () => {
  const { Drafts, draftOutputs } = require("../../src/shader-graph/drafts");
  const wave = { id: "sample:wave", stage: "pixel", inputs: [], outputs: [{ id: "out", type: "vec4" }] };
  const rgba = { id: "rgba", stage: "any", inputs: [{ id: "rgb", type: "vec3" }, { id: "alpha", type: "float" }], outputs: wave.outputs };
  const drafts = new Drafts();
  drafts.configure([wave, rgba]);
  const place = operation => drafts.change({ type: "place", operation, x: 0, y: 0 });
  const from = place(wave.id);
  const target = place(rgba.id);
  const link = (output, input) => drafts.wire({ from, output, target, input, epoch: drafts.epoch }, []);
  assert.deepEqual(draftOutputs(wave).map(p => p.id), ["out", "r", "g", "b", "a", "rgb"]);
  assert.equal(wave.outputs.length, 1);
  assert.throws(() => link("rgb", "alpha"));
  link("rgb", "rgb");
  link("a", "alpha");
  assert.deepEqual(drafts.items.get(target).links, { rgb: { from, output: "rgb" }, alpha: { from, output: "a" } });
});

test("result names survive draft proposals and stale edits cannot rename a newer result", () => {
  const { Drafts } = require("../../src/shader-graph/drafts");
  const drafts = new Drafts();
  drafts.configure([{ id: "subtractVec2", inputs: [], outputs: [{ id: "out", type: "vec2" }] }]);
  const place = () => drafts.change({ type: "place", operation: "subtractVec2", x: 0, y: 0 });
  const from = place();
  const edit = { type: "nameDraft", from, text: "p", revision: 0 };
  drafts.change(edit);
  assert.throws(() => drafts.change(edit), /changed/);
  assert.throws(() => drafts.change({ ...edit, from: place() }), /already/);
  assert.throws(() => drafts.change({ ...edit, revision: 1, text: "p.x" }), /GLSL/);
  const proposal = () => drafts.proposal({ from, output: "x", epoch: drafts.epoch });
  assert.equal(proposal().nodes[0].resultName, "p");
  drafts.change({ ...edit, revision: 1, text: "" });
  assert.equal(proposal().nodes[0].resultName, undefined);
});

test("a grouped return keeps the fragment output without a redundant effect card", () => {
  const nodes = [
    { id: "stage", kind: "function_definition", function: { name: "effect" } },
    { id: "return", kind: "return_statement", parent: 0 },
    { id: "outer", kind: "parenthesized_expression", parent: 1, socket: { boundary: true, stage: "pixel", type: "vec4" } },
    { id: "inner", kind: "parenthesized_expression", parent: 2 },
    { id: "tint", kind: "binary_expression", operator: "*", parent: 3, socket: { type: "vec4", input: true } },
  ];
  const graph = { nodes, layout: { positions: {}, collapsed: [] } };
  const compact = projectFlow(graph);
  assert.deepEqual(compact.nodes.map(n => n.data.title), ["Fragment Output", "Multiply"]);
  assert.equal(compact.nodes[0].data.boundary, "pixel");
  assert.equal(projectFlow({ ...graph, syntax: true }).nodes.length, nodes.length);
});

test("shared calculations fit in columns, follow port order and keep manual offsets", () => {
  const { arrangeCalculations } = require("../../src/shader-graph/webview/calculation-layout");
  const cards = ["uv", "p", "water", "sky", "color"].map(id => ({
    id, width: 176, height: id === "water" ? 232 : 110,
    handles: [{ type: "target", id: "top", y: 60 }, { type: "target", id: "bottom", y: 90 }],
    position: { x: id === "p" ? 24 : 0, y: 4900 }, data: { origin: { x: 0, y: 4900 } },
  }));
  const edges = [
    ["uv", "p"], ["uv", "water"], ["p", "sky"], ["p", "water"],
    ["water", "color", "bottom"], ["sky", "color", "top"],
  ].map(([source, target, targetHandle]) => ({ source, target, targetHandle }));
  arrangeCalculations(cards, edges);
  const { uv, p, water, sky, color } = Object.fromEntries(cards.map(c => [c.id, c]));
  assert(uv.position.x < p.position.x && p.position.x < sky.position.x && sky.position.x < color.position.x);
  assert.equal(p.position.x - p.data.origin.x, 24);
  assert.equal(sky.position.x, water.position.x);
  assert(sky.position.y + sky.height < water.position.y);
  assert(cards.every(card => Math.abs(card.position.y) < 240));
  const first = structuredClone(cards);
  arrangeCalculations(cards, edges);
  assert.deepEqual(cards, first);
  arrangeCalculations(cards, [...edges, { source: "color", target: "uv" }]);
  assert.deepEqual(cards, first);
});
