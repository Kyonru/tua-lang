"use strict";

// Exercise the same operation signatures the installed extension receives.
// The checked-in inventory is the independent list of names and types.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { LspClient, pathToFileURL } = require("../scripts/lsp-profile-common");
const { Drafts } = require("../src/shader-graph/drafts");

function portList(ports) {
  return ports.map(p => p.label + " · " + (p.type === "Image" ? "image" : p.type)).join(", ") || "—";
}

function checkCatalog(operations) {
  const aliases = { Power: "pow", Modulo: "mod", Lerp: "mix" };
  const rows = fs.readFileSync(path.join(__dirname, "shader-graph-inventory.csv"), "utf8")
    .split(/\r?\n/).filter(line => /^[^,]+,(?:M2,|M6,A,[^,]+,Verified,)/.test(line) && !line.startsWith("W"));
  assert.equal(rows.length, 74 + 15);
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
    assert.equal(op.stage, vertex.includes(id) ? "vertex" : pixel.includes(id) ? "pixel" : "any", id);
    if (!op.outputs.length) continue;
    const target = add(key);
    for (const input of inputs) {
      const wire = type => drafts.wire({ from: sources.get(type), output: "out", target,
        input: input.id, epoch: drafts.epoch, documentVersion: 1 }, []);
      assert.throws(() => wire(input.type === "float" ? "vec2" : "float"), /matching socket/);
      wire(input.type);
      checked++;
    }
  }
  console.log("Shader catalog", rows.length, "operations and boundaries,", checked, "input pairs accepted and mismatches refused");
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
