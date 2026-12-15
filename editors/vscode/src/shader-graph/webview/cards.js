"use strict";

const { operations } = require("../drafts");
const { width, portY } = require("./projection");

function draftNode(card, index, documentVersion) {
  const { title, input } = operations.get(card.operation);
  const node = { ...card, kind: "draft", label: title, input };
  const height = 110;
  return {
    id: card.id, type: "draft", width, height, measured: { width, height },
    position: card.position, zIndex: 10, draggable: true,
    handles: [{ id: null, type: "source", position: "right", x: width - 6, y: portY - 6, width: 12, height: 12 }],
    data: { node, index, category: "Math", documentVersion },
  };
}

function canConnectDraft(node) {
  return !!(node?.numeric && node.expressionInput && node.floatOwner != null
    && node.wire?.scalar === "float" && !node.wire.name);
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

module.exports = { draftNode, canConnectDraft, trackRange, resolvePin };
