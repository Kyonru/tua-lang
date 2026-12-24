"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const { validateCases, parseBounds, captureHtml } = require("../../src/inspector/layout-captures");
const cases = require("../../../../examples/framework/moonpost/tests/layout-preview.json");

test("explicit layout scenarios reject unbounded inputs and unsafe markup", () => {
  assert.equal(validateCases(cases).length, 4);
  for (const patch of [{ id: "../bad" }, { width: 4096 }, { locale: "<x>" }, { fontScale: 0 }, { id: "wide" }]) {
    assert.throws(() => validateCases([cases[0], { ...cases[1], ...patch }]));
  }
  for (const line of ["<x>\t1\t2\t3\t4\t5\t6", "root\tNaN\t2\t3\t4\t5\t6"]) {
    assert.throws(() => parseBounds(line));
  }
});

test("a captured overflow links to its node path with no webview script", () => {
  const nodes = parseBounds("root/1-note\t10\t20\t350\t90\t0\t12");
  const html = captureHtml([{ ...cases[0], nodes, frame: Buffer.alloc(0) }]);
  assert.match(html, /href="#wide-0"/);
  assert.match(html, /root\/1-note/);
  assert.match(html, /height \+12 px/);
  assert.doesNotMatch(html, /<script/);
});

test("regressions keep original bounds and distinguish pixel-only changes and restored frames", () => {
  const { compareLayouts } = require("../../src/inspector/layout-captures");
  const view = { ...cases[0], pixels: "a", nodes: [{ name: "note", y: 12 }] };
  const delta = compareLayouts([view], [{ ...view, pixels: "b" }]);
  assert.equal(delta[0].pixels, true);
  assert.deepEqual(delta[0].bounds, []);
  const moved = compareLayouts([view], [{ ...view, nodes: [{ name: "note", y: 18 }] }]);
  assert.equal(moved[0].bounds[0].before.y, 12);
  assert.equal(moved[0].bounds[0].after.y, 18);
  assert.deepEqual(compareLayouts([view], [structuredClone(view)]), []);
});

test("comparison links changes to paths without trusting baseline names", () => {
  const nodes = parseBounds("root/1-note\t10\t20\t350\t90\t0\t0");
  const changes = [{ id: "wide", bounds: [
    { name: "root/1-note", before: { ...nodes[0], width: 360 }, after: nodes[0] },
    { name: "<img onerror=bad>" },
  ] }];
  const html = captureHtml([{ ...cases[0], nodes, frame: Buffer.alloc(0) }], changes);
  assert.match(html, /href="#view-wide"/);
  assert.match(html, /id="view-wide"/);
  assert.match(html, /360, 90 → 10, 20, 350, 90/);
  assert.doesNotMatch(html, /<img onerror/);
});

test("changed overflow is visible even if the rectangle stays put", () => {
  const { compareLayouts } = require("../../src/inspector/layout-captures");
  const nodes = parseBounds("root/1-note\t10\t20\t350\t90\t0\t0");
  const current = { ...cases[0], nodes, frame: Buffer.alloc(0) };
  const prior = { ...current, nodes: [{ ...nodes[0], dy: 12 }] };
  const html = captureHtml([current], compareLayouts([prior], [current]));
  assert.match(html, /1 box<\/li>/);
  assert.match(html, /350, 90 \(height \+12 px\) → 10, 20, 350, 90/);
});
