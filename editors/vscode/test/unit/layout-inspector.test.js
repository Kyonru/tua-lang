"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { readLayouts, layoutGroup, findLayout } = require("../../src/inspector/layout");
const { normalizeOptions } = require("../../src/inspector/options");

test("layout instrumentation is opt-in, bounded and never rearranges the game", t => {
  assert(!normalizeOptions().categories.includes("layouts"));
  assert.deepEqual(normalizeOptions({ categories: ["layouts"] }).categories, ["layouts"]);
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const result = spawnSync(lua, [
    path.resolve(__dirname, "../fixtures/layout-inspector.lua"),
    path.resolve(__dirname, "../../assets/inspector"),
    path.resolve(__dirname, "../../../../vendor/runtime"),
  ], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const { layouts } = JSON.parse(result.stdout);
  assert(layouts.limited);
  assert.equal(readLayouts(layouts).rows.size, 80);
  assert(Buffer.byteLength(result.stdout) < 96000);
});

test("layout rows require a real parent and resolve origins locally", () => {
  const row = { kind: "box", width: 90, height: 30, count: 0 };
  const origin = { name: "label", path: "/game/src/main.tua", file: "main.tua", line: 3 };
  const layouts = readLayouts({ frame: 9, selected: 2, pickLimited: true, rows: [
    { ...row, id: 1, kind: "row", count: 1 },
    { ...row, id: 2, parent: 1, origin: { path: "forged" } },
    { ...row, id: 3, parent: 3 }, { ...row, id: 1, parent: 2 },
  ] }, item => item.id === 2 ? origin : undefined);
  assert.equal(layouts.rows.size, 2);
  const entry = { session: { active: true }, connectionGeneration: 4, snapshot: { layouts }, status: "connected" };
  const group = layoutGroup(entry, "test");
  assert(group.children.some(row => row.label === "Pick search limited"));
  const child = findLayout(group, 2);
  assert.equal(child.label, "label");
  assert.deepEqual(child.arguments, ["test:layouts:4", "select", 2]);
  assert.equal(child.origin, origin);
  entry.status = "disconnected";
  const stale = layoutGroup(entry, "test");
  assert.equal(findLayout(stale, 2).command, undefined);
  assert.equal(stale.children.length, 1);
});
