"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { explainConsoleEntry } = require("../../src/workspace/console-explanations");

function explain(text, source, failure = "runtime") {
  return explainConsoleEntry({ severity: "error", raw: text, text, failure }, source);
}

test("named nil failures offer an actionable fix and cite verified code", () => {
  const source = { verified: true, lines: [
    { number: 3, text: "  local missing: any = nil" },
    { number: 4, text: "  print(missing.value)", active: true },
  ] };
  const result = explain("attempt to index local 'missing' (a nil value)", source);
  assert.match(result.summary, /local 'missing' is nil/);
  assert.match(result.action, /if missing ~= nil/);
  assert.match(result.evidence, /Line 3/);
  assert.equal(explain("attempt to index local 'missing' (a nil value)", { ...source, stale: true }).evidence, undefined);
  assert.equal(explain("attempt to index local 'missing' (a nil value)", { ...source, verified: false }).evidence, undefined);
  assert.match(explain("attempt to call field 'start' (a nil value)").action, /receiver, method spelling/);
});

test("runtime arguments, modules, launch and shader errors identify concrete next checks", () => {
  assert.match(explain("bad argument #2 to 'setColor' (number expected, got nil)").summary, /Argument 2.*nil.*number/);
  assert.match(explain("module 'combat.enemy' not found").action, /combat\/enemy\.tua/);
  assert.match(explain("Error validating pixel shader code: ERROR").action, /GLSL diagnostics/);
  assert.match(explain("Failed to start love: spawn ENOENT").action, /executable/);
  assert.match(explain("attempt to perform arithmetic on local 'health' (a nil value)").summary, /health.*nil/);
  assert.match(explain("cannot open assets/foo.png: No such file").action, /exact casing/);
});

test("test comparison reports expected and actual values without guessing at the cause", () => {
  const result = explain("Expected objects to be equal.\nPassed in:\n(number) 1\nExpected:\n(number) 2", undefined, "test");
  assert.match(result.summary, /expected \(number\) 2.*received \(number\) 1/);
  assert.equal(explainConsoleEntry({ severity: "warn", text: "attempt to index nil" }), undefined);
});
