"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { arrange } = require("../../src/shader-graph/webview/arrange");

function card(id, x, y, height = 90) {
  return { id, width: 176, height, position: { x, y }, data: { canPosition: true, origin: { x, y } } };
}

test("arranging twice keeps the helper fixed and every selected card clear", () => {
  const cards = [card("a", 0, 0), card("b", 180, 40), card("c", 350, 40), card("helper", 245, 0, 180)];
  const selection = new Set(["a", "b", "c"]);
  const edges = ["a", "b"].map(source => ({ source, target: "c" }));
  const run = () => arrange(cards, edges, selection, "arrange");
  for (const { id, dx, dy } of run()) {
    const p = cards.find(c => c.id === id).position;
    p.x += dx;
    p.y += dy;
  }
  assert.deepEqual(cards[3].position, { x: 245, y: 0 });
  for (const a of cards) for (const b of cards) {
    if (a === b) continue;
    assert(Math.abs(a.position.x - b.position.x) >= 176 || a.position.y + a.height <= b.position.y ||
      b.position.y + b.height <= a.position.y);
  }
  assert(run().every(d => !d.dx && !d.dy));
});

test("alignment and equal gaps respect card sizes and reject insufficient room atomically", () => {
  const cards = [card("a", 0, 0, 140), card("b", 20, 100), card("c", 50, 510)];
  const selection = new Set(["a", "b", "c"]);
  const run = mode => arrange(cards, [], selection, mode);
  assert.deepEqual(run("align-x").map(d => d.dx), [0, -20, -50]);
  assert.deepEqual(run("space-y").map(d => d.dy), [0, 180, 0]);
  assert.deepEqual(run("space-x").map(d => d.dx), [0, 188, 366]);
  assert.deepEqual(run("align-y").map(d => d.dy), [0, -100, -510]);
  cards.push(card("blocker", 0, 0, 4000));
  assert.throws(() => run("arrange"), /Not enough room/);
  assert.deepEqual(cards[1].position, { x: 20, y: 100 });
});
