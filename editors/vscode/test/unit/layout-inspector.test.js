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

test("properties follow selection, reject stale edits and keep source paths out of the page", () => {
  const { properties, route } = require("../../src/inspector/layout-properties");
  const origin = { name: "book", path: "/game/src/board.tua", file: "src/board.tua", line: 4 };
  const rows = new Map([[1, { kind: "row", label: "hud" }], [2, { parent: 1, kind: "box", origin }]]);
  const layouts = { rows, selected: 2, detail: { editable: true, target: { width: 144, height: 44 } } };
  const sent = [];
  const entry = { session: { id: "test", active: true }, options: { categories: ["layouts"] },
    snapshot: { layouts }, connectionGeneration: 1, status: "connected",
    connection: { layout: (...args) => sent.push(args) } };
  const result = properties(entry);
  assert.deepEqual(result.names, ["hud", "book"]);
  assert.equal(result.source, "board.tua:4");
  assert(!JSON.stringify(result).includes("/game"));
  const trial = (field, value) => route(entry, { key: result.key, type: "trial", field, value });
  trial("hover", 256);
  trial("width", 190);
  for (const pair of [["reset", 0], ["width\nstop", 1], ["fillWidth", 0], ["height", -1],
    ["gap", 1.5], ["padding", 65536], ["hover", 3]]) trial(...pair);
  route(entry, { key: result.key, type: "source", path: "/wrong" }, null, value => assert.equal(value, origin));
  layouts.selected = 1;
  trial("width", 120);
  layouts.selected = 2;
  entry.connectionGeneration++;
  trial("width", 120);
  entry.status = "disconnected";
  assert.equal(properties(entry).status, "offline");
  assert.deepEqual(sent, [["hover", 2, 256], ["width", 2, 190]]);
});
