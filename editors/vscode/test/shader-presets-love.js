"use strict";

// Generate real editor patches, reopen from disk and compare rendered pixels.
// Run from the repository root after cargo build -p tua-cli.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { LspClient, pathToFileURL } = require("../scripts/lsp-profile-common");

async function run() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-presets-"));
  const client = new LspClient(path.resolve(process.argv[2] || "target/debug/tua"), root);
  const fixture = fs.readFileSync(path.join(__dirname, "shader-presets/layer.glsl"), "utf8");
  let version = 0;
  async function open(file, text, includeOperations = false) {
    const name = path.join(root, file);
    fs.writeFileSync(name, text);
    const textDocument = { uri: pathToFileURL(name).href };
    client.notify("textDocument/didOpen", { textDocument: { ...textDocument,
      version: ++version, languageId: "glsl", text: fs.readFileSync(name, "utf8") } });
    const params = { textDocument, documentVersion: version };
    const graph = await client.request("tua/shaderGraph", { ...params, includeOperations });
    assert(!graph.incomplete && !graph.truncated, file);
    return { ...graph,
      edit: change => client.request("tua/shaderGraphEdit", { ...params, ...change }),
      close: () => client.notify("textDocument/didClose", { textDocument }) };
  }
  try {
    fs.writeFileSync(path.join(root, "tua.toml"), 'source = "."\n');
    await client.start();
    await client.request("initialize", { rootUri: pathToFileURL(root).href, capabilities: {} });
    client.notify("initialized", {});
    const initial = await open("fixture.glsl", fixture, true);
    const { templates } = initial;
    initial.close();
    const inventory = fs.readFileSync(path.join(__dirname, "shader-graph-inventory.csv"), "utf8")
      .split(/\r?\n/).filter(row => /^P\d+,M7,/.test(row));
    const ids = [];
    let publicSpecs = 0;
    let added = 0;
    for (const { op, source, symbol, helper } of templates) {
      const id = op.id.slice(7);
      ids.push(id);
      const row = inventory.find(row => row.split(",")[5] === op.title);
      // Presets past P36 have no reference row. Their images are still checked.
      const spec = row?.match(/Public controls (.*?) \| Graph/);
      if (spec) {
        publicSpecs++;
        for (const field of spec[1].split(/, (?=[A-Z])/)) {
          const [label, type, ...values] = field.replace(" · ", ":").replace(/[[\],]/g, "").split(/:| (?=[\d-])/);
          const port = op.inputs.find(p => p.label.toLowerCase() === label.replaceAll(" ", "").toLowerCase()
            || (type === "image" && p.default === "noiseTexture"));
          assert(port, op.title + " " + field);
          assert.equal(port.type.toLowerCase(), type);
          if (type !== "image") assert.deepEqual(port.default.split(" ").map(Number), values.map(Number), field);
        }
      }
      if (row) assert.equal(source.includes("extern number time;"), /,Both animated,|,Feather animated only,/.test(row), id);
      else added++;
      const graph = await open("fixture.glsl", fixture);
      const full = await graph.edit({ action: "replacePreset", preset: op.id });
      assert.equal(full.oldText, fixture);
      assert.equal(full.newText, source);
      const vertex = op.stage === "vertex";
      const sample = graph.nodes.find(n => n.builtin?.title === "Texel");
      const patch = await graph.edit({ action: vertex ? "insertStage" : "wrapPreset", preset: op.id, node: sample.id });
      graph.close();
      const layered = vertex ? fixture + patch.newText : fixture.replace(patch.oldText, () => patch.newText);
      assert(layered.includes("/* retained */"));
      assert.equal(layered.split(helper).length, 2);
      for (const [suffix, text] of [["", source], ["-layer", layered]]) {
        const saved = await open(id + suffix + ".glsl", text);
        const definition = saved.nodes.findIndex(n => n.function?.name === symbol);
        assert(definition >= 0 && saved.nodes.some(n => n.callee === definition), id);
        assert.deepEqual(saved.nodes[definition].function.inputs, op.inputs.map(p => p.label));
        saved.close();
      }
    }
    assert.equal(publicSpecs, 9);
    assert.equal(new Set(ids).size, ids.length);
    assert.equal(inventory.length, 36);
    assert.equal(ids.length, 36 + added, "every inventory preset exists");
    assert.equal(added, 14);
    const reflection = fs.readFileSync(path.resolve(__dirname, "../../../examples/features/src/assets/preset-layers.glsl"), "utf8");
    const graph = await open("reflection.glsl", reflection);
    const wave = templates.find(t => t.op.id === "sample:wave");
    assert(reflection.includes(wave.helper));
    const calls = graph.nodes.filter(n => graph.nodes[n.callee]?.function?.name === wave.symbol);
    assert.equal(calls.length, 2);
    const reset = await graph.edit({ action: "resetPreset", node: calls[1].id, preset: wave.op.id });
    assert.equal(reset.oldText, "0.006, 180.0, 0.015");
    assert.equal(reset.newText, "0.025, 28.0, 1.6");
    // Edit only the second call through the same typed patch as the card.
    const lines = reflection.split("\n");
    const offset = ({ line, character }) => lines.slice(0, line).reduce((n, s) => n + s.length + 1, character);
    const strength = graph.nodes.find(n => n.numeric && n.range.start.line === calls[1].range.start.line
      && reflection.slice(offset(n.range.start), offset(n.range.end)) === "0.006");
    const change = await graph.edit({ action: "replace", node: strength.id, text: "0.018" });
    graph.close();
    const edited = reflection.slice(0, offset(change.range.start)) + change.newText + reflection.slice(offset(change.range.end));
    assert.equal(edited, reflection.replace(", 0.006,", ", 0.018,"));
    const reopened = await open("reflection-edited.glsl", edited);
    assert.equal(reopened.nodes.filter(n => reopened.nodes[n.callee]?.function?.name === wave.symbol).length, 2);
    reopened.close();
    const assets = path.resolve(__dirname, "../../../examples/features/src/assets");
    const authored = process.env.TUA_TEST_ASTRONAUT_OUTPUT || path.join(assets, "astronaut.glsl");
    fs.copyFileSync(authored, path.join(root, "authored.glsl"));
    fs.copyFileSync(path.join(assets, "player.png"), path.join(root, "player.png"));
    fs.writeFileSync(path.join(root, "ids.txt"), ids.join("\n"));
    for (const file of ["main.lua", "reference.lua"]) {
      fs.copyFileSync(path.join(__dirname, "shader-presets", file), path.join(root, file));
    }
    const result = spawnSync(process.env.TUA_LOVE_BIN || "love", [root], { stdio: "inherit", timeout: 90000 });
    if (result.error) throw result.error;
    assert.equal(result.status, 0, "preset image comparisons");
  } finally {
    client.child?.kill();
    fs.rmSync(root, { recursive: true, force: true });
  }
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
