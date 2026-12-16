"use strict";

const { draftOutputs } = require("../drafts");
const operations = new Map();
const { width, portY, freePosition } = require("./projection");

function draftHeight(op) {
  const color = op.id === "vec3Constant" || op.id === "vec4Constant";
  return (color ? 140 : 110) + (Math.max(1, op.inputs.length, draftOutputs(op).length) - 1) * 26;
}

function wirePosition(items, drop, op, port, top, bottom) {
  // Put the chosen input on the wire endpoint, leaving the card in view
  // near canvas edges and clearing existing cards when space is tight.
  const height = draftHeight(op);
  const x = Math.max(top.x, Math.min(drop.x, bottom.x - width));
  const y = Math.max(top.y, Math.min(drop.y - portY - 26 * op.inputs.indexOf(port), bottom.y - height));
  return freePosition(items, { x, y }, width, height, {
    left: top.x, right: bottom.x, top: top.y, bottom: bottom.y,
  });
}

function draftNode(card, index, documentVersion) {
  const recipe = operations.get(card.operation);
  const op = { ...recipe, outputs: draftOutputs(recipe) };
  const node = { ...card, kind: "draft", label: op.title, op };
  node.issues = require("../diagnostics").draftIssues(node, documentVersion);
  const color = op.id === "vec3Constant" || op.id === "vec4Constant";
  const height = draftHeight(op);
  const handles = (ports, source) => ports.map((port, i) => ({
    id: source ? port.id : card.id + ":" + port.id, type: source ? "source" : "target",
    position: source ? "right" : "left", x: source ? width - 6 : -6,
    y: portY + 26 * i - 6, width: 12, height: 12,
  }));
  return {
    id: card.id, type: "draft", width, height, measured: { width, height },
    position: card.position, zIndex: 10, draggable: true,
    handles: [...handles(op.outputs, true), ...handles(op.constant ? [] : op.inputs, false)],
    data: { node, index, color, category: op.category, documentVersion },
  };
}

// Follow the actual range through document changes, never a recycled syntax
// index. A replacement that crosses either boundary invalidates the pin.
function trackRange(pin, edits) {
  if (!pin || pin.lost) return pin;
  const next = { ...pin };
  for (const { start, end, length } of edits) {
    const delta = length - (end - start);
    if (end <= pin.start) {
      next.start += delta;
      next.end += delta;
    } else if (start < pin.end) {
      if (start < pin.start || end > pin.end
          || (start === pin.start && end === pin.end && (!pin.numeric || !length))) return { lost: true };
      next.end += delta;
    }
  }
  return next;
}

function resolvePin(pin, nodes) {
  if (!pin || pin.lost) return;
  const matches = nodes.filter(node => node.start === pin.start && node.end === pin.end
    && node.kind === pin.kind && node.operator === pin.operator
    && node.builtin?.title === pin.builtin?.title);
  if (matches.length === 1) return matches[0];
}

module.exports = { operations, draftNode, draftHeight, wirePosition, trackRange, resolvePin };
