"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { Drafts } = require("../../src/shader-graph/drafts");

function setup() {
  const drafts = new Drafts();
  const port = (id, value = "0.0") => ({ id, type: "float", default: value });
  const op = (id, inputs, replacements) => ({
    id, inputs, outputs: [port("out")], stage: "any", replacements,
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
