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

const { cleanFrames, changeFrame, visibleFrames } = require("../../src/shader-graph/decorations");
const a = "a".repeat(64);
const b = "b".repeat(64);
const frame = { label: "Wave", members: [a, b], extraX: 12, extraY: 0 };

test("frames ignore missing or ambiguous members and cannot be replaced by a stale split", () => {
  const layout = {};
  changeFrame(layout, null, frame);
  assert.throws(() => changeFrame(layout, { ...frame, label: "Old" }, null), /another view/);
  const nodes = [card(1, 0, 0), card(2, 250, 0)];
  nodes[0].data.node = { key: a };
  nodes[1].data.node = { key: b };
  assert.deepEqual(visibleFrames(layout.frames, nodes)[0].ids, [1, 2]);
  assert.deepEqual(visibleFrames(layout.frames, nodes.slice(1)), []);
  assert.deepEqual(visibleFrames(layout.frames, [...nodes, nodes[0]]), []);
  assert.deepEqual(cleanFrames([frame, { ...frame }]), {});
  assert.deepEqual(cleanFrames([{ ...frame, members: [a, a] }, { ...frame, extraY: -1 }]), {});
  assert.deepEqual(cleanFrames([{ ...frame, source: "ignored" }]), { frames: [frame] });
  changeFrame(layout, frame, null);
  assert.deepEqual(layout, {});
});

const { routeKeys, cleanRoutes, changeRoute } = require("../../src/shader-graph/decorations");

test("bends match one projected input and ignore stale, orphaned or ambiguous routes", () => {
  const c = "c".repeat(64);
  const d = "d".repeat(64);
  const nodes = [a, b, c, d].map((key, id) => ({ id, key }));
  const cards = nodes.map(node => ({ id: node.id, data: { node } }));
  const edges = [2, 3].map(id => ({ id, source: 0, sourceHandle: "x", target: 1, targetHandle: id }));
  const keys = routeKeys(cards, edges, nodes);
  const key = keys.get(2);
  assert(key && keys.get(3) && key !== keys.get(3));
  const layout = {};
  const item = { bend: { x: -47, y: 91 } };
  const live = new Set([a, b, c, d]);
  changeRoute(layout, key, undefined, item, live);
  assert.deepEqual(cleanRoutes(layout.routes), layout);
  assert.equal(layout.routes[keys.get(3)], undefined);
  assert.throws(() => changeRoute(layout, key, undefined, null, live), /another view/);
  assert.deepEqual(cleanRoutes({ [key]: { bend: { x: 2e9, y: 0 } }, bad: item }), {});
  assert.equal(routeKeys(cards, edges, nodes.slice(0, 2)).size, 0);
  nodes[3].key = c;
  assert.equal(routeKeys(cards, edges, nodes).size, 0);
  changeRoute(layout, key, item, null, live);
  assert.deepEqual(layout, {});
});

const { usesOf, dockRoutes } = require("../../src/shader-graph/webview/reroutes");

test("identical reroute names never merge outputs, functions or channels", () => {
  const folded = (source, target, sourceHandle = "x") => ({
    type: "folded", source, target, sourceHandle, data: { route: { label: "Phase" } },
  });
  const edges = [folded(1, 2), folded(3, 4), folded(1, 4, "y"), folded(1, 5)];
  assert.deepEqual(usesOf(edges[0], edges), [edges[0], edges[3]]);
  assert.deepEqual(usesOf(edges[1], edges), [edges[1]]);
  const cards = [1, 2, 3, 4, 5].map(id => card(id, id * 480, 100));
  const drawn = dockRoutes(edges, cards);
  assert.notEqual(drawn[0].data.from.y, drawn[3].data.from.y);
  assert.deepEqual(drawn.map(e => e.target), [2, 4, 4, 5]);
  assert.deepEqual(cleanRoutes({ bad: { label: "Phase" } }), {});
  const key = [a, b, b, "out"].join(":");
  const valid = { label: "Phase", bend: { x: -1, y: 2 } };
  assert.deepEqual(cleanRoutes({ [key]: { ...valid, target: "redirect" } }), { routes: { [key]: valid } });
  assert.deepEqual(cleanRoutes({ [key]: { label: " " } }), {});
});
