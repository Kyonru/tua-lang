"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { attachDiagnostics, draftIssues, rawErrors, diagnosticRows } = require("../../src/shader-graph/diagnostics");

test("compiler lines follow the reported call and clear after repair", () => {
  const node = (kind, label, start, parent) => ({
    kind, label, start, end: start + label.length, parent, range: { start: { line: 1 } },
  });
  const nodes = [node("return_statement", "return fine(x) + broken(x);", 10),
    node("identifier", "fine", 17, 0), node("function_call", "broken(x)", 27, 0), node("identifier", "broken", 27, 2)];
  const error = { start: 10, end: 11, line: 1, label: "glslang · vertex", target: "desktop",
    text: "shader does not compile for desktop (vertex stage): 'broken': undeclared identifier",
    raw: "ERROR: 1:2: 'broken' :  undeclared identifier" };
  attachDiagnostics(nodes, [error, { ...error, target: "gles" }]);
  assert.deepEqual(nodes.filter(n => n.diagnostics), [nodes[2]]);
  assert.equal(nodes[2].diagnostics.length, 2);
  const rows = diagnosticRows(nodes[2].diagnostics);
  assert.equal(rows.length, 1);
  assert.deepEqual([...rows[0].targets], ["desktop", "GLES"]);
  assert.equal(rawErrors(nodes[2]), error.raw);
  attachDiagnostics(nodes, []);
  assert.equal(rawErrors(nodes[2]), "");
  assert(!nodes.some(n => n.diagnostics));
  attachDiagnostics(nodes, [{ ...error, start: 17, end: 21, text: "ambiguous overload", raw: undefined }]);
  assert(nodes[1].diagnostics);
  assert.equal(rawErrors(nodes[1]), "");
});

test("draft repair hints distinguish missing and stale inputs from valid defaults", () => {
  const node = { op: { inputs: ["A", "B", "C"].map(id => ({ id, label: id })) },
    links: { A: { missing: "gain" }, B: { from: "id", documentVersion: 3 } } };
  assert.deepEqual(draftIssues(node, 4), ["A needs gain.", "B refers to an earlier shader version."]);
  delete node.links.A;
  assert.deepEqual(draftIssues(node, 3), []);
  assert.equal(node.diagnostics, undefined);
});
