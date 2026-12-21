"use strict";

// Validators often report column one. Prefer a unique quoted identifier on
// that line, then the enclosing statement. Never search other source lines.
function attachDiagnostics(nodes, diagnostics) {
  for (const node of nodes) delete node.diagnostics;
  for (const diagnostic of diagnostics) {
    const line = nodes.filter(n => n.range.start.line === diagnostic.line);
    const name = diagnostic.text.match(/'([a-z_]\w*)'\s*:/i)?.[1];
    const identifiers = line.filter(n => n.kind === "identifier" && n.label === name);
    const match = nodes.filter(n => n.start <= diagnostic.start && n.end >= diagnostic.end);
    const named = identifiers.length === 1 ? identifiers[0] : undefined;
    const parent = nodes[named?.parent];
    const exact = diagnostic.start !== diagnostic.end && match.findLast(n =>
      n.start === diagnostic.start && n.end === diagnostic.end);
    const node = match.find(n => n.uniform) || exact ||
      (parent?.kind === "function_call" ? parent : named) ||
      line.find(n => n.kind.endsWith("_statement") || n.kind.endsWith("_declaration")) ||
      match.at(-1) || line[0];
    if (node) (node.diagnostics ||= []).push(diagnostic);
  }
}

function diagnosticRows(diagnostics) {
  const rows = new Map();
  for (const { label, text, target } of diagnostics) {
    const key = JSON.stringify([label, text]);
    if (!rows.has(key)) rows.set(key, { label, text, targets: new Set() });
    if (target) rows.get(key).targets.add(target === "gles" ? "GLES" : target);
  }
  return [...rows.values()];
}

function rawErrors(node) {
  return [...new Set((node?.diagnostics || []).map(d => d.raw).filter(Boolean))].join("\n");
}

function draftIssues(node, version) {
  const problems = [];
  for (const port of node.op.inputs) {
    const link = node.links[port.id];
    if (link?.missing) problems.push(port.label + " needs " + link.missing + ".");
    else if (link?.documentVersion != null && link.documentVersion !== version) {
      problems.push(port.label + " refers to an earlier shader version.");
    }
  }
  return problems;
}

module.exports = { attachDiagnostics, rawErrors, draftIssues, diagnosticRows };
