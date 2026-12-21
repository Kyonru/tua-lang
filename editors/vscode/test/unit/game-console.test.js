"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const { ConsoleBuffer, sourceLocation } = require("../../src/workspace/console-buffer");
const session = { id: "one", cwd: "/game" };

test("console collapses repeats within a session and filters module and severity", () => {
  const buffer = new ConsoleBuffer(3);
  buffer.append(session, "\x1b[31m[warn] [combat] low health\x1b[0m");
  buffer.append(session, "[warn] [combat] low health");
  buffer.append({ ...session, id: "two" }, "[warn] [combat] low health");
  assert.equal(buffer.entries.length, 3);
  assert.equal(buffer.filtered().length, 2);
  assert.equal(buffer.filtered()[0].count, 2);
  assert.equal(buffer.filtered({ session: "one", severity: "warn", module: "combat" }).length, 1);
  assert.equal(buffer.filtered({ severity: "error" }).length, 0);
});

test("console bounds memory and keeps changed source mappings distinct", () => {
  const buffer = new ConsoleBuffer(2);
  buffer.append(session, "error", { location: { path: "/game/a.tua", line: 1 } });
  buffer.append(session, "error", { location: { path: "/game/a.tua", line: 2 } });
  assert.equal(buffer.entries.length, 2);
  buffer.append(session, "x".repeat(20000));
  assert.equal(buffer.entries.length, 2);
  assert.equal(buffer.entries[1].text.length, 16000);
  assert.equal(buffer.entries[0].location.line, 2);
  buffer.clear();
  assert.equal(buffer.entries.length, 0);
});

test("a mapped traceback frame on stderr is an error even without an error keyword", () => {
  const buffer = new ConsoleBuffer();
  const entry = buffer.append(session, "build/main.lua:17: attempt to index nil", {
    stream: "stderr", location: { path: "/game/src/main.tua", line: 8, character: 0 },
  });
  assert.equal(entry.severity, "error");
  assert.deepEqual(entry.location, { path: "/game/src/main.tua", line: 8, character: 0 });
});

test("mapped errors preserve spaces and convert source coordinates to editor positions", () => {
  assert.deepEqual(sourceLocation("/my game/src/player.tua:42 (generated build/player.lua:80)", "/game"), { path: "/my game/src/player.tua", line: 41, character: 0 });
  assert.deepEqual(sourceLocation("error: src/player.tua:8:3", "/game"), { path: "/game/src/player.tua", line: 7, character: 2 });
  assert.equal(sourceLocation("ordinary output", "/game"), undefined);
});

test("absolute traceback paths retain the workspace spelling through a symlink", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-console-source-"));
  try {
    const real = path.join(root, "real game");
    const alias = path.join(root, "game");
    fs.mkdirSync(path.join(real, "src"), { recursive: true });
    fs.symlinkSync(real, alias, "dir");
    assert.deepEqual(sourceLocation(`${real}/src/main.tua:7:2: error`, alias),
      { path: `${alias}/src/main.tua`, line: 6, character: 1 });
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("console groups a runtime traceback while preserving separate streams and ordinary prints", () => {
  const buffer = new ConsoleBuffer();
  assert.equal(buffer.append(session, "error count 0").severity, "info");
  const logged = buffer.append(session, "[error] [combat] handled");
  assert.equal(logged.failure, undefined);
  const first = buffer.append(session, "Error: player.lua:42: attempt to index a nil value", { stream: "stdout" });
  buffer.append({ ...session, id: "peer" }, "peer message", { stream: "stdout" });
  const trace = buffer.append(session, "stack traceback:", { stream: "stdout" });
  assert.equal(trace.id, first.id);
  assert.equal(trace.failure, "runtime");
  buffer.append(session, "\tplayer.lua:42: in function 'update'", { stream: "stdout", location: { path: "/game/player.tua", line: 41 } });
  assert.equal(trace.frames.length, 2);
  assert.equal(trace.frames[1].location.line, 41);
  assert.equal(buffer.filtered({ search: "in function" }).length, 1);
  assert.equal(buffer.filtered({ session: "peer" }).length, 1);
  buffer.clear("one");
  assert.equal(buffer.entries.length, 1);
});

test("output line decoder preserves fragmented UTF-8, CRLF and trailing output", () => {
  const { OutputLines } = require("../../src/workspace/output-lines");
  const lines = [];
  const decoder = new OutputLines(line => lines.push(line));
  const encoded = Buffer.from("日本語\r\nlast");
  decoder.write(encoded.subarray(0, 2));
  decoder.write(encoded.subarray(2, 10));
  decoder.write(encoded.subarray(10));
  decoder.finish();
  assert.deepEqual(lines, ["日本語", "last"]);
});

test("structured events retain typed fields, filter nested paths and collapse by payload", () => {
  const buffer = new ConsoleBuffer();
  const wire = (sequence, fields) => "[tua-log:v1] " + JSON.stringify({
    v: 1, sequence, level: "debug", scope: "combat", event: "enemy.spawned", fields,
    source: "main.lua", line: 17,
  });
  const fields = { enemy: "ogre", health: 7, alive: true, position: { x: 12.5 }, tags: ["elite"] };
  const first = buffer.append(session, wire(1, fields));
  buffer.append(session, wire(2, fields));
  buffer.append(session, wire(3, { ...fields, health: 8 }));
  const peer = buffer.append({ ...session, id: "peer" }, wire(1, fields));
  assert.equal(first.record.fields.health, 7);
  assert.equal(first.record.fields.alive, true);
  assert.equal(first.text, "enemy.spawned");
  assert.equal(first.severity, "debug");
  assert.equal(first.module, "combat");
  assert.equal(first.failure, undefined);
  assert.equal(peer.session.id, "peer");
  assert.equal(buffer.filtered({ session: "one", search: "position.x" }).length, 2);
  assert.equal(buffer.filtered({ session: "one", search: "tags[1]" })[0].count, 2);
  assert.equal(buffer.filtered({ session: "one", collapse: false }).length, 3);
  assert.notEqual(buffer.entries[0].raw, buffer.entries[1].raw);
});

test("unknown, malformed and oversized structured records remain visible as raw warnings", () => {
  const buffer = new ConsoleBuffer();
  for (const line of [
    "[tua-log:v2] {}",
    "[tua-log:v1] {",
    "[tua-log:v1] " + JSON.stringify({ v: 1, sequence: 1, level: "info", scope: "game", event: "malformed", fields: [] }),
    "[tua-log:v1] " + JSON.stringify({ v: 1, sequence: 1, level: "info", scope: "game", event: "oversize", fields: { value: "x".repeat(17000) } }),
  ]) {
    const entry = buffer.append(session, line);
    assert.equal(entry.severity, "warn");
    assert.equal(entry.record, undefined);
    assert.equal(entry.failure, undefined);
    assert(entry.raw.startsWith("[tua-log:"));
  }
  assert.equal(buffer.append(session, '{"event":"ordinary"}').severity, "info");
});

test("an event containing traceback-shaped field text stays separate from an earlier failure", () => {
  const buffer = new ConsoleBuffer();
  const error = buffer.append(session, "Error: main.lua:4: attempt to index nil", { stream: "stdout" });
  buffer.append(session, "stack traceback:", { stream: "stdout" });
  const line = "[tua-log:v1] " + JSON.stringify({
    v: 1, sequence: 1, level: "info", scope: "game", event: "recovered",
    fields: { message: "main.lua:4: in function update" },
  });
  const entry = buffer.append(session, line, { stream: "stdout" });
  assert.notEqual(entry.id, error.id);
  assert.equal(entry.record.event, "recovered");
  assert.equal(error.frames.length, 1);
});

test("a selected multiplayer session collapses its own consecutive events despite interleaved peer output", () => {
  const buffer = new ConsoleBuffer();
  const first = { v: 1, sequence: 1, time: 1780000000000, level: "debug", scope: "combat", event: "spawned", fields: { health: 85 } };
  const line = record => "[tua-log:v1] " + JSON.stringify(record);
  buffer.append(session, line(first));
  buffer.append({ ...session, id: "peer" }, line(first));
  buffer.append(session, line({ ...first, sequence: 2, time: first.time + 1000 }));
  assert.equal(buffer.filtered({ session: session.id }).length, 1);
  assert.equal(buffer.filtered({ session: session.id })[0].count, 2);
  assert.equal(buffer.filtered().length, 3);
  assert.equal(buffer.filtered({ session: session.id, collapse: false }).length, 2);
});

test("identical output from distinct source revisions is not collapsed", () => {
  const buffer = new ConsoleBuffer();
  const location = { path: "/game/player.tua", line: 3 };
  buffer.append(session, "same", { location, sourceStamp: { hash: "old" } });
  buffer.append(session, "same", { location, sourceStamp: { hash: "new" } });
  assert.equal(buffer.filtered().length, 2);
});
