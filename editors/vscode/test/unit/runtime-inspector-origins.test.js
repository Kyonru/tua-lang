"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { RuntimeOrigins, bindingAtLine } = require("../../src/inspector/origins");

test("runtime binding names cover typed stores, pools, signals, states, worlds and multiline arguments", () => {
  for (const [kind, helper] of [["stores", "store"], ["pools", "objectPool"], ["signals", "signal"], ["states", "stateMachine"], ["ecs", "ecs.world"], ["inputs", "input"], ["audio", "audioSystem"]]) {
    assert.deepEqual(bindingAtLine(`local player: any = ${helper}({\n  score = 0\n})\n`, 3, kind), { name: "player", line: 1, character: 6 });
    assert.equal(bindingAtLine(`shared.player = ${helper}({})`, 1, kind).name, "shared.player");
  }
  assert.equal(bindingAtLine("local events = SignalBus.new()", 1, "signals").name, "events");
  assert.equal(bindingAtLine("local bullets = makePool({})", 1, "pools", "makePool").name, "bullets");
});

test("runtime names do not guess through comments, strings, nested constructors or multi-assignments", () => {
  for (const source of ["-- local player = store({})", 'print("local player = store({})")', "local a, b = store({}), store({})", "return store({})", "local parent = store({ child = store({}) })", "local result = factory(store({}))"]) {
    assert.equal(bindingAtLine(source, 1, "stores"), undefined, source);
  }
  assert.equal(bindingAtLine('--[[\nlocal fake = store({})\n]]\nlocal real = store({ text = "})" })', 4, "stores").name, "real");
});

test("origins map creation lines to Tua names, reject external paths, and reset on reconnect", t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-origins-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const outputDirectory = path.join(root, "build"); fs.mkdirSync(outputDirectory);
  const sourcePath = path.join(root, "state.tua");
  fs.writeFileSync(sourcePath, "-- shared state\nlocal player = store({\n score = 0\n})\n");
  fs.writeFileSync(path.join(outputDirectory, "state.lua"), "local __tua_store = require('tuastore')\nlocal player = __tua_store({})\n");
  const origins = new RuntimeOrigins(() => ({ sourcePath, lineMappings: [{ generatedLine: 2, sourceLine: 2 }] }));
  const entry = { outputDirectory, session: { cwd: root }, connectionGeneration: 1 };
  const object = { id: 1, kind: "stores", source: "@state.lua", line: 2 };
  assert.deepEqual(origins.describe(entry, object), { path: sourcePath, line: 2, character: 6, name: "player", generated: false, file: "state.tua" });
  assert.equal(origins.describe(entry, { ...object, source: "@../../private.lua" }), undefined);
  assert.equal(origins.describe(entry, { ...object, source: "=dynamic chunk" }), undefined);
  fs.writeFileSync(sourcePath, "-- changed source\nlocal session = store({})\n");
  entry.connectionGeneration++;
  assert.equal(origins.describe(entry, object).name, "session");
  const fallback = new RuntimeOrigins().describe(entry, object);
  assert.equal(fallback.path, path.join(outputDirectory, "state.lua"));
  assert.equal(fallback.generated, true);
  assert.equal(fallback.name, "player");
});

function writeGenerated(root, text) {
  fs.writeFileSync(path.join(root, "main.lua.map.json"), "{}");
  fs.writeFileSync(path.join(root, "main.lua"), text);
  return require("node:crypto").createHash("sha256").update(text).digest("hex");
}

test("layouts keep launch revisions for collapsed nodes and reject ambiguous movements", t => {
  const { currentOrigin } = require("../../src/inspector/origins");
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-layout-source-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const sourcePath = path.join(root, "main.tua");
  const text = "local image = Layout.box()\nlocal destination = Layout.box({ width = 260 })\n";
  fs.writeFileSync(sourcePath, text);
  fs.writeFileSync(path.join(root, "main.lua.map.json"), "{}");
  const sourceHash = require("node:crypto").createHash("sha256").update(text).digest("hex");
  const revision = writeGenerated(root, text);
  const origins = new RuntimeOrigins(() => ({ sourcePath, sourceHash, generatedHash: revision, lineMappings: [{ generatedLine: 2, sourceLine: 2 }] }));
  const entry = { outputDirectory: root, session: { cwd: root }, connectionGeneration: 1 };
  origins.capture(entry);
  fs.writeFileSync(sourcePath, "-- moved\n" + text);
  const origin = origins.describe(entry, { kind: "layouts", revision, constructor: "box", source: "@main.lua", id: 2, line: 2 });
  assert.equal(origin.name, "destination");
  assert.equal(currentOrigin(origin, "-- moved\n" + text).line, 3);
  assert.equal(currentOrigin(origin, text + text), undefined);
  assert.equal(currentOrigin(origin, text.replace("260", "280")), undefined);
  assert.equal(currentOrigin(origin, "-- moved\n" + text, true), undefined);
});

test("write-back requires a unique mapped width literal, current source and unchanged trial", async t => {
  const { literalWidth } = require("../../src/inspector/origins");
  const { layoutEdits } = require("../../src/inspector/layout-edit");
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-layout-edit-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const sourcePath = path.join(root, "main.tua");
  const entry = { session: { cwd: root }, outputDirectory: root };
  const data = { unique: true, original: 124, originalMode: "fixed", temporary: 100 };
  function mapped(text) {
    fs.writeFileSync(sourcePath, text);
    const sourceHash = require("node:crypto").createHash("sha256").update(text).digest("hex");
    const revision = writeGenerated(root, text);
    const origins = new RuntimeOrigins(() => ({ sourceHash, sourcePath, generatedHash: revision,
      lineMappings: [{ generatedLine: 1, sourceLine: 1 }] }));
    origins.capture(entry);
    return origins.describe(entry, { id: 1, revision, kind: "layouts", constructor: "box", source: "@main.lua", line: 1 });
  }
  for (const width of ["62 * 2", "computed", "124, minWidth = 110", "124, width = 124", "124 }) local b = Layout.box({ width = 124"]) {
    const text = "local image = Layout.box({ width = " + width + " })";
    assert.equal(literalWidth(mapped(text), text, data), undefined);
  }
  const { literalEdits } = require("../../src/inspector/origins");
  const multiple = "local image = Layout.box({ width = 124, height = 80, padding = 6 })";
  const multiOrigin = mapped(multiple);
  const before = { width: { mode: "fixed", minimum: 124 }, height: { mode: "fixed", minimum: 80 },
    padding: { top: 6, left: 6, bottom: 6, right: 6 } };
  const next = { unique: true, changes: before, width: { mode: "fixed", minimum: 90 },
    height: { mode: "fixed", minimum: 50 }, top: 9, left: 9, bottom: 9, right: 9 };
  assert.deepEqual(literalEdits(multiOrigin, multiple, next).map(e => e.name), ["padding", "height", "width"]);
  assert.equal(literalEdits(multiOrigin, multiple, { ...next, left: 8 }), undefined);
  assert.equal(literalEdits(multiOrigin, multiple, { ...next, height: { mode: "fit" } }), undefined);
  const text = "local image = Layout.box({ width = 124 })";
  const origin = mapped(text);
  assert.equal(literalWidth(origin, "-- edit\n" + text, data), undefined);
  assert.equal(literalWidth(origin, text, { ...data, unique: false }), undefined);
  const edit = literalWidth(origin, text, data);
  assert.equal(text.slice(edit.start, edit.start + edit.length), "124");
  const document = { version: 1, getText: () => text, offsetAt: p => p, uri: "main.tua" };
  let applied = 0, preview, provider, live = { origin, data };
  const vscode = {
    workspace: {
      isTrusted: true, openTextDocument: async () => document,
      registerTextDocumentContentProvider(_, p) { provider = p; return { dispose() {} }; },
      applyEdit() { applied++; return true; },
    },
    Range: class { constructor(_, start, __, end) { Object.assign(this, { start, end }); } },
    Position: class {}, Uri: { file: s => s, parse: s => s },
    WorkspaceEdit: class { replace(_, range, value) { assert.equal(value, "100"); assert.equal(range.start, edit.start); } },
    commands: { executeCommand(command, _, uri) {
      if (command === "vscode.diff") preview = provider.provideTextDocumentContent(uri);
      else return [{ uri: "tua:/builtins/Layout.box.luau" }];
    } },
    window: { showInformationMessage: () => "Apply to source", showTextDocument() {}, showWarningMessage() {} },
  };
  const edits = layoutEdits(vscode);
  await edits.apply(() => live);
  assert.equal(preview, text.replace("124", "100"));
  assert.equal(applied, 1);
  vscode.window.showInformationMessage = () => { document.version++; return "Apply to source"; };
  await edits.apply(() => live);
  vscode.window.showInformationMessage = () => { live = undefined; return "Apply to source"; };
  await edits.apply(() => live);
  assert.equal(applied, 1);
  edits.dispose();
});

test("a lazy load from a different build cannot edit the neighboring literal", t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "layout-revision-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const sourcePath = path.join(root, "main.tua");
  const text = "local image = Layout.box({ width = 124 })\nlocal sibling = Layout.box({ width = 124 })";
  fs.writeFileSync(sourcePath, text);
  const revision = writeGenerated(root, text);
  const origins = new RuntimeOrigins(() => ({ sourcePath, sourceHash: revision, generatedHash: revision,
    lineMappings: [{ generatedLine: 2, sourceLine: 2 }] }));
  const entry = { outputDirectory: root, session: { cwd: root } };
  origins.capture(entry);
  const node = { kind: "layouts", constructor: "box", source: "@main.lua", id: 1, line: 2 };
  assert.equal(origins.describe(entry, { ...node, revision }).name, "sibling");
  const rebuilt = writeGenerated(root, "-- shifted\n" + text);
  writeGenerated(root, text);
  assert.equal(origins.describe(entry, { ...node, revision: rebuilt }), undefined);
  assert.equal(origins.describe(entry, node), undefined);
  writeGenerated(root, "-- stale map\n" + text);
  const stale = { ...entry };
  origins.capture(stale);
  assert.equal(origins.describe(stale, { ...node, revision }), undefined);
});

test("HUD and weighted boxes resolve while duplicate constructors stay ambiguous", t => {
  const { currentOrigin } = require("../../src/inspector/origins");
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "layout-helpers-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const sourcePath = path.join(root, "main.tua");
  const snippets = JSON.parse(fs.readFileSync(path.join(__dirname, "../../snippets/tua.code-snippets"), "utf8"));
  const hud = Object.values(snippets).find(item => item.prefix === "layouthud").body[2].replace("$1", "score");
  const text = [hud, "local label = Layout.box({ width = Layout.fill(2) })",
    "local a = Layout.box() local b = Layout.box()"].join("\n");
  fs.writeFileSync(sourcePath, text);
  const revision = writeGenerated(root, text);
  const origins = new RuntimeOrigins(() => ({ sourcePath, sourceHash: revision, generatedHash: revision,
    lineMappings: [1, 2, 3].map(line => ({ generatedLine: line, sourceLine: line })) }));
  const entry = { outputDirectory: root, session: { cwd: root } };
  origins.capture(entry);
  const resolve = (line, constructor) => currentOrigin(origins.describe(entry, {
    kind: "layouts", revision, source: "@main.lua", id: line, line, constructor,
  }), text);
  assert.equal(resolve(1, "row").name, "hud");
  assert.equal(resolve(2, "box").name, "label");
  assert.equal(resolve(3, "box"), undefined);
});

test("new layout IDs reuse one binding per revision and constructor, never instance state", t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "layout-sites-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const sourcePath = path.join(root, "main.tua");
  const text = "local a = Layout.row({ children = { Layout.box() } })\nlocal b = Layout.box()";
  fs.writeFileSync(sourcePath, text);
  const revision = writeGenerated(root, text);
  let lookups = 0;
  const origins = new RuntimeOrigins(() => ({ sourcePath, sourceHash: revision, generatedHash: revision,
    get lineMappings() {
      lookups++;
      return [1, 2].map(n => ({ generatedLine: n, sourceLine: n }));
    } }));
  const entry = { outputDirectory: root, session: { cwd: root }, connectionGeneration: 1 };
  origins.capture(entry);
  const row = { kind: "layouts", constructor: "row", source: "@main.lua", revision, line: 1 };
  const first = origins.describe(entry, { ...row, id: 1 });
  assert.equal(first.name, "a");
  assert.equal(first.character, 6);
  for (let id = 2; id <= 1000; id++) assert.equal(origins.describe(entry, { ...row, id }), first);
  assert.equal(lookups, 1);
  assert.equal(origins.describe(entry, { ...row, constructor: "box", id: 1 }).name, undefined);
  assert.equal(origins.describe(entry, { ...row, constructor: "box", line: 2, id: 2 }).name, "b");
  entry.connectionGeneration++;
  assert.notEqual(origins.describe(entry, { ...row, id: 1 }), first);
  assert.equal(lookups, 4);
});
