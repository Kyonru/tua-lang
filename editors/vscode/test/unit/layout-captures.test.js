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
