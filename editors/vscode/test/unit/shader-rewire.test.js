"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { Drafts } = require("../../src/shader-graph/drafts");

function setup() {
  const drafts = new Drafts();
  const port = (id, value = "0.0") => ({ id, type: "float", default: value });
  const op = (id, inputs, replacements) => ({
    id, inputs, outputs: [port("out")], stage: "any", replacements, swappable: id === "subtract",
  });
  drafts.configure([
    op("sin", [port("angle")], ["cos", "acos"]),
    op("cos", [port("angle")], ["sin"]),
    op("acos", [port("value", "1.0")], ["sin"]),
    op("subtract", [port("a"), port("b")]),
  ]);
  const place = operation => drafts.items.get(drafts.change({ type: "place", operation, x: 10, y: 15 }));
  const wire = (from, to, input) => drafts.wire({
    from: from.id, output: "out", target: to.id, input, epoch: drafts.epoch, documentVersion: 4,
  }, []);
  const change = (card, type, data) => drafts.change({ type, from: card.id, revision: card.revision, ...data });
  return { drafts, place, wire, change };
}

test("replace draft maps all values, links and consumers while retaining identity", () => {
  const { place, wire, change } = setup();
  const angle = place("sin");
  const card = place("sin");
  const consumer = place("subtract");
  change(card, "editDraft", { input: "angle", value: "0.375" });
  wire(angle, card, "angle");
  wire(card, consumer, "b");
  change(card, "replaceDraft", { operation: "acos" });
  assert.equal(card.links.value.from, angle.id);
  assert.equal(card.values.value, "0.375");
  assert.equal(consumer.links.b.from, card.id);
  assert.deepEqual(card.position, { x: 10, y: 15 });
  const before = structuredClone(card);
  assert.throws(() => change(card, "replaceDraft", { operation: "subtract" }));
  assert.deepEqual(card, before);
  change(angle, "replaceDraft", { operation: "acos" });
  assert.equal(angle.values.value, "0.0");
});

test("swap draft exchanges the wire, fallback value and inline value in one revision", () => {
  const { drafts, place, wire, change } = setup();
  const source = place("sin");
  const card = place("subtract");
  change(card, "editDraft", { input: "a", value: "0.125" });
  change(card, "editDraft", { input: "b", value: "0.75" });
  wire(source, card, "a");
  const revision = card.revision;
  change(card, "swapDraft");
  assert.equal(card.revision, revision + 1);
  assert.equal(card.links.b.from, source.id);
  assert(!card.links.a);
  assert.deepEqual(card.values, { a: "0.75", b: "0.125" });
  assert.throws(() => drafts.change({ type: "swapDraft", from: card.id, revision }), /changed/);
  assert.throws(() => change(source, "swapDraft"), /compatible/);
});

test("draft transfer keeps the third use, refuses stale links and rolls back cycles", () => {
  const { drafts, place, wire } = setup();
  const source = place("sin");
  const other = place("cos");
  const targets = Array.from({ length: 3 }, () => place("subtract"));
  for (const target of targets) wire(source, target, "a");
  const inputs = targets.slice(0, 2).map(t => t.id + ":a");
  const message = { id: source.id, epoch: drafts.epoch, documentVersion: 4,
    transfer: { from: targets[1].id, channel: "out", output: "out", inputs } };
  const before = structuredClone(drafts.items);
  assert.throws(() => drafts.transfer(message, []), /Input 2.*cycle/);
  assert.deepEqual(drafts.items, before);
  message.transfer.from = other.id;
  drafts.transfer(message, []);
  assert.deepEqual(targets.map(t => drafts.items.get(t.id).links.a.from), [other.id, other.id, source.id]);
  assert.throws(() => drafts.transfer(message, []), /changed/);
  assert.throws(() => drafts.transfer({ ...message, epoch: drafts.epoch }, []), /Input 1/);
});
