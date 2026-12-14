"use strict";

// Independent standard-platform LSP qualification, not the Tua backend.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {
  LspClient,
  completionItems,
  pathToFileURL,

} = require("../../../editors/vscode/scripts/lsp-profile-common");

async function main() {
  const server = path.resolve(process.argv[2]);
  const root = path.resolve(process.argv[3]);
  fs.mkdirSync(root);
  // A tiny shell wrapper supplies the upstream CLI settings (the existing
  // reusable Tua protocol client starts its command with an lsp subcommand).
  const wrapper = path.join(root, "server");
  const settings = path.join(root, "settings.json");
  fs.writeFileSync(
    settings,
    JSON.stringify({ "luau-lsp.platform.type": "standard", "luau-lsp.types.roblox": false }),
  );
  fs.writeFileSync(wrapper, '#!/bin/sh\nexec "$TUA_M1_LUAU_LSP" "$@" --settings "$TUA_M1_SETTINGS"\n', {
    mode: 0o755,
  });
  fs.writeFileSync(path.join(root, ".luaurc"), JSON.stringify({ languageMode: "strict" }));

  const fixtures = path.join(__dirname, "fixtures");
  const flight = path.join(root, "flight.luau");
  const upgrades = path.join(root, "upgrades.luau");
  const main = path.join(root, "main.luau");
  const flightSource = fs.readFileSync(path.join(fixtures, "windward_flight.tua"), "utf8");
  const upgradesSource = fs
    .readFileSync(path.join(fixtures, "windward_upgrades.luau"), "utf8")
    .replace('require("flight")', 'require("./flight")');
  const mainSource = [
    "--!strict",
    'local flight = require("./flight")',
    'local upgrades = require("./upgrades")',
    "local stats = upgrades.defaults()",
    "local isBalanced: boolean = flight.balanced(stats)",
    "return isBalanced",
    "",
  ].join("\n");
  for (const [file, source] of [
    [flight, flightSource],
    [upgrades, upgradesSource],
    [main, mainSource],
  ]) {
    fs.writeFileSync(file, source);
  }

  const client = new LspClient(wrapper, root, {
    env: {
      ...process.env,
      TUA_M1_LUAU_LSP: server,
      TUA_M1_SETTINGS: settings,
    },
    requestTimeoutMs: 20000,
  });
  await client.start();
  const evidence = {};
  const uri = (file) => pathToFileURL(file).href;
  const query = (file, source, substring, offset) => ({
    textDocument: { uri: uri(file) },
    position: (() => {
      const index = source.indexOf(substring);
      assert(index >= 0, substring);
      const prefix = source.slice(0, index + offset);
      const lines = prefix.split("\n");
      return { line: lines.length - 1, character: lines.at(-1).length };
    })(),
  });
  const edit = (file, version, text) =>
    client.notify("textDocument/didChange", {
      textDocument: { uri: uri(file), version },
      contentChanges: [{ text }],
    });
  try {
    evidence.initialize = await client.request("initialize", {
      processId: process.pid,
      rootUri: uri(root),
      capabilities: {},
      workspaceFolders: [{ uri: uri(root), name: "windward-slice" }],
    });
    client.notify("initialized", {});
    for (const [file, source] of [
      [flight, flightSource],
      [main, mainSource],
    ]) {
      client.notify("textDocument/didOpen", {
        textDocument: { uri: uri(file), languageId: "luau", version: 1, text: source },
      });
    }
    const hoverParams = query(main, mainSource, "flight.balanced", "flight.".length + 2);
    evidence.initialHover = await client.request("textDocument/hover", hoverParams);
    const firstHover = JSON.stringify(evidence.initialHover);
    assert.match(firstHover, /balanced/);
    assert.match(firstHover, /boolean/);
    evidence.definition = await client.request("textDocument/definition", hoverParams);
    assert.match(JSON.stringify(evidence.definition), /flight\.luau/);

    const incomplete = mainSource.replace(
      "local isBalanced: boolean = flight.balanced(stats)\nreturn isBalanced",
      "local value = flight.",
    );
    edit(main, 2, incomplete);
    evidence.completion = await client.request(
      "textDocument/completion",
      query(main, incomplete, "flight.", "flight.".length),
    );
    const labels = new Set(completionItems(evidence.completion).map((item) => item.label));
    for (const label of ["balanced", "vertical", "range"]) {
      assert(labels.has(label), JSON.stringify([...labels]));
    }

    edit(main, 3, mainSource);
    const changed = flightSource
      .replace("balanced(stats: FlightStats): boolean", "balanced(stats: FlightStats): string")
      .replace(
        "return drop >= 1.85 and jump >= 2.75 and jump <= 7.6 and boostJump >= 4.70 and fullBoost <= 15.5",
        'return "changed"',
      );
    assert.notEqual(changed, flightSource);
    edit(flight, 2, changed);
    evidence.overlayHover = await client.request("textDocument/hover", hoverParams);
    const secondHover = JSON.stringify(evidence.overlayHover);
    assert.match(secondHover, /balanced/);
    assert.match(secondHover, /string/);
    assert.notEqual(firstHover, secondHover);
    assert.equal(fs.readFileSync(flight, "utf8"), flightSource);
    console.log("Upstream standard virtual-file hover, definition, completion and unsaved overlay passed");
  } finally {
    fs.writeFileSync(path.join(root, "responses.json"), JSON.stringify(evidence, null, 2));
    fs.writeFileSync(path.join(root, "lsp.stderr"), client.stderr);
    await client.request("shutdown", null);
    client.notify("exit", null);
    await client.done();
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
