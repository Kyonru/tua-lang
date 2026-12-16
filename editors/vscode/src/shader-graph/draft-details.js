"use strict";

const { cleanDetails } = require("./node-details");

// Ranges are UTF-16 line/column pairs relative to the replacement, which
// may include declarations, helper definitions and the old operand.
function draftDetails(chain, cards, patch, start) {
  if (!chain?.trackOrigins) return;
  const notes = new Map();
  const lines = [start];
  for (const match of patch.newText.matchAll(/\n/g)) lines.push(start + match.index + 1);
  const offset = position => lines[position.line] + position.character;
  const seen = new Set();
  for (const { index, range } of patch.draftRanges || []) {
    const card = cards.get(chain.nodes[index]?.id);
    if (!card?.annotation) continue;
    seen.add(index);
    const key = offset(range.start) + ":" + offset(range.end);
    const previous = notes.get(key);
    // A pass-through split and its input can emit a single expression.
    // Keep both notes together, or leave the drafts intact if they won't fit.
    if (previous) {
      const join = (field, separator) => [...new Set([previous[field], card.annotation[field]])].filter(Boolean).join(separator);
      const merged = cleanDetails({ label: join("label", " · "), description: join("description", "\n\n") });
      if (!merged) throw Error("These drafts share one card. Shorten their combined label or description before connecting.");
      notes.set(key, merged);
    } else notes.set(key, card.annotation);
  }
  if (chain.nodes.some((n, i) => cards.get(n.id)?.annotation && !seen.has(i))) {
    throw Error("Update the Tua server to connect drafts with node details.");
  }
  return notes;
}

// Select the expression represented by the compact card, using only the
// server's tree and ranges. Parentheses are normally folded into that card.
function connectedDetails(nodes, notes) {
  const ranges = new Map();
  const child = new Map();
  for (const node of nodes) {
    const parent = nodes[node.parent];
    if (parent?.kind === "parenthesized_expression" && node.kind !== "comment") child.set(parent, node);
    ranges.set(node.start + ":" + node.end, node);
  }
  const changes = new Map();
  for (const [range, details] of notes) {
    let node = ranges.get(range);
    while (child.has(node)) node = child.get(node);
    if (node?.kind === "identifier" && nodes[node.parent]?.kind === "field_expression") node = nodes[node.parent];
    if (!node?.detailKey) continue;
    changes.set(node.detailKey, { previous: node.annotation, details });
  }
  return changes;
}

module.exports = { draftDetails, connectedDetails };
