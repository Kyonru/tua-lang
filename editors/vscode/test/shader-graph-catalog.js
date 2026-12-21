"use strict";

// Exercise the same operation signatures the installed extension receives.
// The checked-in inventory is the independent list of names and types.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { LspClient, pathToFileURL } = require("../scripts/lsp-profile-common");
const { Drafts } = require("../src/shader-graph/drafts");
const { draftDetails, connectedDetails } = require("../src/shader-graph/draft-details");
const { assignKeys } = require("../src/shader-graph/layout-keys");

function portList(ports) {
  return ports.map(p => p.label + " · " + (p.type === "Image" ? "image" : p.type)).join(", ") || "—";
}

function checkCatalog(operations) {
  const aliases = { Power: "pow", Modulo: "mod", Lerp: "mix" };
  const rows = fs.readFileSync(path.join(__dirname, "shader-graph-inventory.csv"), "utf8")
    .split(/\r?\n/).filter(line => /^[^,]+,(?:M2,|M6,[ABCDE],)/.test(line) && !/^W\d+,/.test(line));
  assert.equal(rows.length, 74 + 108);
  const drafts = new Drafts();
  drafts.configure(operations);
  const sources = new Map();
  const add = operation => drafts.change({ type: "place", operation, x: 0, y: 0 });
  for (const id of ["float", "vec2Constant", "vec3Constant", "vec4Constant", "sprite", "transformMatrix"]) {
    sources.set(drafts.catalog.get(id).outputs[0].type, add(id));
  }
  let checked = 0;
  for (const row of rows) {
    const id = row.split(",")[0];
    const key = aliases[id] || id[0].toLowerCase() + id.slice(1);
    const op = drafts.catalog.get(key);
    assert(op, id);
    const inputs = op.constant ? [] : op.inputs;
    const contract = "In " + portList(inputs) + " | Out " + portList(op.outputs);
    assert(row.includes(contract), id + " differs from inventory: " + contract);
    const vertex = ["VertexPosition", "VertexWave2D", "TransformMatrix", "MatVecMul", "VertexOutput"];
    const pixel = ["TextureColor", "TextureCoords", "ScreenCoords", "VertexColor", "SampleTexture", "FragmentOutput"];
    const pixelOnly = pixel.includes(id) || /,M6,[BD],/.test(row) || row.split(",")[6] === "Symmetry"
      || (row.includes(",M6,E,") && !["SDFBoolean", "SDFSoftBoolean"].includes(id));
    assert.equal(op.stage, vertex.includes(id) ? "vertex" : pixelOnly ? "pixel" : "any", id);
    if (!op.outputs.length) continue;
    const target = add(key);
    for (const input of inputs) {
      const wire = type => drafts.wire({ from: sources.get(type), output: "out", target,
        input: input.id, epoch: drafts.epoch, documentVersion: 1 }, []);
      assert.throws(() => wire(input.type === "float" ? "vec2" : "float"), /matching socket/);
      wire(input.type);
      checked++;
    }
    drafts.discard([target]);
  }
  console.log("Shader catalog", rows.length, "operations and boundaries,", checked, "input pairs accepted and mismatches refused");
}

// Save each exact proposal in a disposable project and re-open the file.
// A new snapshot must recover the chosen result from GLSL alone.
async function reopenOperations(client, root, operations, batch, expected) {
  const file = path.join(root, batch + ".glsl");
  const textDocument = { uri: pathToFileURL(file).href };
  let version = 0;
  async function open(text) {
    fs.writeFileSync(file, text);
    client.notify("textDocument/didOpen", { textDocument: {
      ...textDocument, version: ++version, languageId: "glsl", text: fs.readFileSync(file, "utf8"),
    } });
    return client.request("tua/shaderGraph", { textDocument, documentVersion: version });
  }
  const close = () => client.notify("textDocument/didClose", { textDocument });
  let checked = 0;
  for (const op of operations) {
    for (const [index, output] of op.outputs.entries()) {
      const body = output.type === "vec2" ? "Texel(t, uv)"
        : output.type === "vec3" ? "vec4(vec3(0.25), 1.0)" : "vec4(0.25)";
      const source = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 xy) { return " + body + "; }";
      const graph = await open(source);
      const target = graph.nodes.find(n => n.socket?.input && n.socket.type === output.type);
      assert(target, op.title);
      const chain = { trackOrigins: true, root: { from: "draft-test", output: output.id },
        nodes: [{ id: "draft-test", operation: op.id }] };
      const patch = await client.request("tua/shaderGraphEdit", { textDocument, documentVersion: version,
        action: "chain", node: target.id, chain });
      close();
      const saved = source.slice(0, patch.range.start.character) + patch.newText + source.slice(patch.range.end.character);
      const { nodes, incomplete, truncated } = await open(saved);
      assert(!incomplete && !truncated, op.title);
      const call = nodes.findIndex(n => nodes[n.callee]?.function?.operation === op.id);
      assert(call >= 0 && nodes[call].socket, op.title);
      // The note belongs on the call, even when the output is read from
      // a generated temporary after the helper definition and invocation.
      const annotation = { label: op.title, description: output.label };
      const cards = new Map([["draft-test", { annotation }]]);
      const notes = draftDetails(chain, cards, patch, patch.range.start.character);
      const lines = [0];
      for (const match of saved.matchAll(/\n/g)) lines.push(match.index + 1);
      for (const node of nodes) {
        const { start, end } = node.range;
        node.start = lines[start.line] + start.character;
        node.end = lines[end.line] + end.character;
      }
      assignKeys(nodes, saved, {}, new Map());
      const details = connectedDetails(nodes, notes);
      assert.equal(details.size, 1, op.title);
      assert.deepEqual(details.get(nodes[call].detailKey)?.details, annotation, op.title);
      if (op.outputs.length > 1) {
        assert.deepEqual(nodes[call].results.map(p => p.label), op.outputs.map(p => p.label));
        assert(nodes.some(n => n.resultSource?.[0] === call && n.resultSource[1] === index
          && n.socket?.type === output.type), op.title + " · " + output.label);
      } else {
        assert.equal(nodes[call].socket.type, output.type, op.title);
        assert(nodes[call].socket.input, op.title);
      }
      close();
      checked++;
    }
  }
  assert.equal(checked, expected);
  console.log(batch, "reopened", checked, "saved results with the selected channel and type");
}

async function checkOverlap(client, textDocument, wave) {
  const source = require("./shader-stress")(wave);
  const timings = [];
  let superseded = 0;
  let version = 1;
  for (let run = 0; run < 12; run++) {
    const requests = [];
    for (let i = 0; i < 20; i++) {
      version++;
      const text = source.replace("0.01", "0." + (700 + i));
      client.notify("textDocument/didChange", {
        textDocument: { ...textDocument, version }, contentChanges: [{ text }],
      });
      requests.push(client.request("tua/shaderGraph", { textDocument, documentVersion: version }));
    }
    const start = performance.now();
    const responses = await Promise.allSettled(requests);
    timings.push(performance.now() - start);
    for (const [i, result] of responses.entries()) {
      if (result.status === "rejected") {
        assert([-32800, -32801].includes(result.reason.code) && i !== 19, result.reason.message);
        superseded++;
      } else assert.equal(result.value.documentVersion, version - 19 + i);
    }
    const latest = responses.at(-1).value;
    assert(!latest.incomplete && !latest.truncated && latest.nodes.length >= 1000);
    const amplitude = latest.nodes.find(n => n.numeric && n.range.start.line === 5
      && n.range.start.character === wave.split("\n")[5].indexOf("0.01"));
    const edit = documentVersion => client.request("tua/shaderGraphEdit", {
      textDocument, documentVersion, node: amplitude.id, action: "replace", text: "0.5",
    });
    await assert.rejects(edit(version - 1), { code: -32801 });
    assert.equal((await edit(version)).oldText, "0.719");
  }
  timings.sort((a, b) => a - b);
  console.log("SHADER_OVERLAP", JSON.stringify({ version, superseded, median: (timings[5] + timings[6]) / 2, p95: timings[11] }));
}

async function run() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-catalog-"));
  const client = new LspClient(path.resolve(process.argv[2] || "target/release/tua"), root);
  try {
    const source = fs.readFileSync(path.resolve(__dirname, "../../../examples/features/src/assets/typed-wires.glsl"), "utf8");
    const file = path.join(root, "example.glsl");
    fs.writeFileSync(path.join(root, "tua.toml"), 'source = "."\n');
    fs.writeFileSync(file, source);
    const textDocument = { uri: pathToFileURL(file).href };
    await client.start();
    await client.request("initialize", { rootUri: pathToFileURL(root).href, capabilities: {} });
    client.notify("initialized", {});
    client.notify("textDocument/didOpen", { textDocument: { ...textDocument, version: 1, languageId: "glsl", text: source } });
    const params = { textDocument, documentVersion: 1 };
    const graph = await client.request("tua/shaderGraph", { ...params, includeOperations: true });
    checkCatalog(graph.operations);
    const examples = [...graph.operations, ...graph.templates.map(t => t.op)];
    for (const op of examples) {
      const example = graph.examples[op.id];
      assert(example?.expression && example.units && op.stage, op.id);
    }
    assert.equal(Object.keys(graph.examples).length, examples.length);
    console.log("Offline examples for", examples.length, "operations and presets");
    const catalog = graph.operations;
    await reopenOperations(client, root, catalog.filter(op =>
      ["Color", "Composite"].includes(op.category) && op.id !== "oneMinus"), "M6A", 41);
    await reopenOperations(client, root, catalog.filter(op =>
      ["UV", "Effect", "Fake 3D"].includes(op.category) && op.id !== "sampleTexture"), "M6B", 47);
    await reopenOperations(client, root, catalog.filter(op =>
      ["Complex", "Quaternion", "Symmetry", "Random"].includes(op.category)), "M6C", 27);
    await reopenOperations(client, root, catalog.filter(op =>
      ["Noise", "Pattern", "Halftone"].includes(op.category)), "M6D", 17);
    await reopenOperations(client, root, catalog.filter(op =>
      ["Pixel Perfect", "SDF"].includes(op.category)), "M6E", 20);
    const outputs = graph.nodes.filter(n => n.socket?.boundary);
    assert.deepEqual(outputs.map(n => n.socket.stage), ["vertex", "pixel"]);
    for (const node of outputs) {
      const chain = operation => client.request("tua/shaderGraphEdit", { ...params, node: node.id,
        action: "chain", chain: { root: { from: "draft-1", output: "out" }, nodes: [{ id: "draft-1", operation }] } });
      const vertex = node.socket.stage === "vertex";
      await assert.rejects(chain(vertex ? "vertexColor" : "vertexPosition"), /shader stage/);
      await assert.rejects(chain("float"), /matching type/);
      const patch = await chain(vertex ? "matVecMul" : "sampleTexture");
      assert.equal(patch.newText, vertex ? "(transform_projection * vertex_position)" : "Texel(texture, texture_coords)");
    }
    const wave = fs.readFileSync(path.resolve(__dirname, "../../../examples/features/src/assets/wave.glsl"), "utf8");
    await checkOverlap(client, textDocument, wave);
    assert.equal(fs.readFileSync(file, "utf8"), source);
    console.log("M2 stage returns accepted their own bindings and refused the opposite stage and wrong type");
  } finally {
    client.child?.kill();
    fs.rmSync(root, { recursive: true, force: true });
  }
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
