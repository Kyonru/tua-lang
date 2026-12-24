"use strict";

const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");
const path = require("node:path");
const test = require("node:test");
const Module = require("node:module");

const originalLoad = Module._load;
Module._load = function(request, ...args) {
  if (request === "vscode") return {};
  return originalLoad.call(this, request, ...args);
};
const { DevSourceMaps } = require("../../src/workspace/dev-source-maps");
const { runtimeOutputLocation, sourceStampFor } = require("../../src/workspace/runtime-output-location");
Module._load = originalLoad;

function packet(sourceLine, sourceHash, source = "src/player.tua") {
  const map = Buffer.from(JSON.stringify({
    version: 1, generated: "build/player.lua", source, sourceHash,
    generatedHash: "c".repeat(64), sourceBytes: 42,
    lineMappings: [{ generatedLine: 3, sourceLine }],
  }));
  const id = createHash("sha256").update(map).digest("hex").slice(0, 32);
  const base64 = map.toString("base64");
  return {
    chunk: "tua-rev-" + id + ".lua",
    parts: [
      `[tua-dev-map:v1] ${id} 1/2 ${base64.slice(0, 100)}`,
      `[tua-dev-map:v1] ${id} 2/2 ${base64.slice(100)}`,
    ],
  };
}

test("Dev source maps distinguish old and new closures with identical generated lines", () => {
  const cwd = path.resolve("game");
  const revisions = new DevSourceMaps(cwd, path.join(cwd, "build"));
  const earlier = packet(2, "a".repeat(64));
  const later = packet(8, "b".repeat(64));
  for (const item of [earlier, later]) {
    for (const part of item.parts) assert(revisions.accept(part));
  }
  for (const [item, expectedLine, expectedHash] of [[earlier, 1, "a"], [later, 7, "b"]]) {
    const line = `Error: ${item.chunk}:3: attempt to index nil`;
    const location = runtimeOutputLocation(line, cwd, revisions.mapsFor(line, []));
    assert.equal(location.path, path.join(cwd, "src/player.tua"));
    assert.equal(location.line, expectedLine);
    assert.equal(sourceStampFor(location, new Map()).hash, expectedHash.repeat(64));
  }
  const invalid = packet(4, "d".repeat(64), "../outside.tua");
  assert(revisions.accept(invalid.parts[0]));
  assert.equal(revisions.accept(invalid.parts[1]), false);
  assert.deepEqual(revisions.mapsFor(invalid.chunk, []), []);
  assert.equal(revisions.accept(later.parts[1]), false);
  assert.equal(revisions.accept(later.parts[0]), true);
  assert.equal(revisions.accept(later.parts[1].replace(/.$/, "A")), false);
});

test("layout navigation follows verified reload packets and keeps them read-only", t => {
  const fs = require("node:fs");
  const { RuntimeOrigins, currentOrigin, literalWidth } = require("../../src/inspector/origins");
  const cwd = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "layout-reload-"));
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }));
  fs.mkdirSync(path.join(cwd, "src"));
  const source = "local player = Layout.box({ width = 124 })";
  fs.writeFileSync(path.join(cwd, "src/player.tua"), source);
  const outputDirectory = path.join(cwd, "build");
  const devSourceMaps = new DevSourceMaps(cwd, outputDirectory);
  const entry = { session: { cwd }, outputDirectory, devSourceMaps };
  const origins = new RuntimeOrigins();
  const revision = packet(1, createHash("sha256").update(source).digest("hex"));
  const row = { kind: "layouts", source: "@" + revision.chunk, constructor: "box", id: 1, line: 3 };
  assert.equal(origins.describe(entry, row), undefined);
  for (const part of revision.parts) assert(devSourceMaps.accept(part));
  const site = origins.describe(entry, row);
  assert.equal(currentOrigin(site, source).name, "player");
  assert.equal(literalWidth(site, source, { unique: true, originalMode: "fixed", original: 124, temporary: 90 }), undefined);
  const stale = packet(1, "a".repeat(64));
  for (const part of stale.parts) assert(devSourceMaps.accept(part));
  assert.equal(origins.describe(entry, { ...row, source: "@" + stale.chunk }), undefined);
});
