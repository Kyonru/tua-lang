"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const { readSavedLog } = require("../../src/workspace/saved-logs");
const { ConsoleBuffer } = require("../../src/workspace/console-buffer");

function fixture(t, name, contents) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "tua-saved-log-"));
  t.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  const file = path.join(directory, name);
  fs.writeFileSync(file, contents);
  return file;
}

test("read JSON Lines with original timestamps, legacy messages and an incomplete last record", async t => {
  const time = 1780000000000;
  const record = { v: 1, sequence: 1, time, level: "debug", scope: "combat", event: "spawned", fields: { position: { x: 5 } } };
  const file = fixture(t, "game.tua-00000001.jsonl", [
    JSON.stringify(record),
    JSON.stringify({ v: 1, sequence: 2, level: "warn", scope: "game", message: "old message" }),
    '{"v":1,"sequence":3',
  ].join("\r\n"));
  const result = await readSavedLog(file);
  assert.equal(result.incomplete, true);
  assert.equal(result.limited, false);
  assert.equal(result.entries.length, 3);
  assert.deepEqual(result.entries[0].record, record);
  const buffer = new ConsoleBuffer();
  const session = { id: "file", kind: "file", title: "Saved log", active: false };
  for (const entry of result.entries) {
    buffer.append(session, entry.line, { record: entry.record, stream: "file", time: entry.record?.time ?? null });
  }
  assert.equal(buffer.entries[0].time, time);
  assert.equal(buffer.entries[1].time, null);
  assert.equal(buffer.entries[2].severity, "warn");
  assert.equal(buffer.filtered({ search: "position.x" }).length, 1);
  assert.equal(buffer.entries[0].raw, JSON.stringify(record));
});

test("read a bounded recent tail and skip a partial first line", async t => {
  const file = fixture(t, "game.log", "outside " + "ä".repeat(100) + "\nold\r\nnew 1\r\nnew 2\nnew 3");
  const result = await readSavedLog(file, 27, 2);
  assert.equal(result.limited, true);
  assert.equal(result.incomplete, false);
  assert.deepEqual(result.entries.map(entry => entry.line), ["new 2", "new 3"]);
});

test("recognize plain JSON produced by the logger without changing ordinary printed JSON", async t => {
  const record = { v: 1, sequence: 4, level: "info", scope: "game", message: "ready" };
  const file = fixture(t, "game.log", ['{"ordinary":true}', JSON.stringify(record), "[tua-log:v1] " + JSON.stringify(record)].join("\n"));
  const result = await readSavedLog(file);
  assert.equal(result.entries[0].record, undefined);
  assert.deepEqual(result.entries[1].record, record);
  assert.deepEqual(result.entries[2].record, record);
  assert.equal(result.incomplete, false);
});

test("saved session exports selected, filtered, and full records independently", async t => {
  const Module = require("node:module");
  const { ActivityStore } = require("../../src/workspace/activity-store");
  const record = { v: 1, sequence: 1, level: "info", scope: "combat", event: "spawned", fields: { name: "ogre" } };
  const first = JSON.stringify(record);
  const second = JSON.stringify({ v: 1, sequence: 2, level: "warn", scope: "game", message: "low health" });
  const file = fixture(t, "game.jsonl", first + "\n" + second + "\n");
  const directory = path.dirname(file);
  const uri = fsPath => ({ scheme: "file", fsPath });
  const commands = new Map();
  let provider, savePath, receive;
  const disposable = { dispose() {} };
  const vscodeMock = {
    Uri: { file: uri },
    Disposable: { from: (...items) => ({ dispose() { for (const item of items) item.dispose(); } }) },
    commands: {
      registerCommand(name, callback) { commands.set(name, callback); return disposable; },
      executeCommand() {},
    },
    window: {
      registerWebviewViewProvider(_id, value) { provider = value; return disposable; },
      async showSaveDialog() { return uri(savePath); },
      showErrorMessage(message) { assert.fail(message); },
    },
    workspace: {
      getWorkspaceFolder() { return { uri: uri(directory) }; },
      workspaceFolders: [{ uri: uri(directory) }],
      fs: { writeFile: (target, bytes) => fs.promises.writeFile(target.fsPath, bytes) },
      textDocuments: [],
    },
    languages: { getDiagnostics: () => [] },
  };
  const original = Module._load;
  Module._load = function(id, ...args) { return id === "vscode" ? vscodeMock : original.call(this, id, ...args); };
  let registerGameConsole;
  try { ({ registerGameConsole } = require("../../src/workspace/console")); }
  finally { Module._load = original; }
  const store = new ActivityStore();
  const consoleFeature = registerGameConsole(store);
  t.after(() => { consoleFeature.dispose(); store.dispose(); });
  provider.resolveWebviewView({
    visible: true,
    show() {},
    onDidChangeVisibility: () => disposable,
    onDidDispose: () => disposable,
    webview: {
      cspSource: "mock",
      onDidReceiveMessage(callback) { receive = callback; return disposable; },
      postMessage() {},
    },
  });
  receive({ type: "ready" });
  const session = await commands.get("tua.console.openLog")(uri(file));
  assert.equal(consoleFeature.buffer.entries.length, 2);
  receive({ type: "filter", filters: { session, search: "ogre", collapse: true } });
  receive({ type: "select", id: consoleFeature.buffer.entries[0].id });
  savePath = path.join(directory, "selected.log");
  await commands.get("tua.console.exportSelected")();
  assert.equal(fs.readFileSync(savePath, "utf8"), first + "\n");
  savePath = path.join(directory, "filtered.log");
  await commands.get("tua.console.export")();
  assert.equal(fs.readFileSync(savePath, "utf8"), first + "\n");
  savePath = path.join(directory, "session.log");
  await commands.get("tua.console.exportSession")();
  assert.equal(fs.readFileSync(savePath, "utf8"), first + "\n" + second + "\n");
  assert.equal(await commands.get("tua.console.openLog")(uri(file)), session);
  assert.equal(consoleFeature.buffer.entries.length, 2);
});
