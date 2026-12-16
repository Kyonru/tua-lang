"use strict";

const { cleanDetails } = require("./node-details");

// Ranges are UTF-16 line/column pairs relative to the replacement, which
// may include declarations, helper definitions and the old operand.
function replacementKey(patch, start) {
  const lines = [start];
  for (const match of patch.newText.matchAll(/\n/g)) lines.push(start + match.index + 1);
  const offset = position => lines[position.line] + position.character;
  return range => offset(range.start) + ":" + offset(range.end);
}

// Read the current layout at apply time, including edits from another split
// since preview. The server only sees source IDs and replacement ranges.
function extractedDetails(nodes, patch, start) {
  if (!patch.extractedRanges?.length) return;
  const byId = new Map(nodes.filter(n => n.annotation).map(n => [n.id, n.annotation]));
  if (!byId.size) return;
  const key = replacementKey(patch, start);
  const notes = new Map();
  for (const { id, kind, range } of patch.extractedRanges) {
    if (byId.has(id)) notes.set(kind + ":" + key(range), byId.get(id));
  }
  if (notes.size) return notes;
}

// The server maps complete snapshots, including callers outside a helper.
// Only verified identifier and literal edits can reuse indices directly.
function mappedDetails(nodes, patch) {
  const pairs = patch.mappedNodes ?? patch.detachedNodes;
  if (!patch.preserveSlots && !pairs?.length) return;
  const notes = new Map();
  if (patch.preserveSlots) {
    nodes.forEach((node, index) => {
      if (node.annotation) notes.set(index, node.annotation);
    });
  } else {
    for (const [from, to] of pairs) {
      const details = nodes[from]?.annotation;
      if (details) notes.set(to, details);
    }
  }
  if (notes.size) return notes;
}

function draftDetails(chain, cards, patch, start) {
  if (!chain?.trackOrigins) return;
  const notes = new Map();
  const keyFor = replacementKey(patch, start);
  const seen = new Set();
  for (const { index, range } of patch.draftRanges || []) {
    const card = cards.get(chain.nodes[index]?.id);
    if (!card?.annotation) continue;
    seen.add(index);
    const key = keyFor(range);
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
function connectedDetails(nodes, notes, { exact = false } = {}) {
  const ranges = new Map();
  const child = new Map();
  const indexed = typeof notes.keys().next().value === "number";
  for (const node of indexed ? [] : nodes) {
    const parent = nodes[node.parent];
    if (parent?.kind === "parenthesized_expression" && node.kind !== "comment") child.set(parent, node);
    const prefix = exact ? node.kind + ":" : "";
    ranges.set(prefix + node.start + ":" + node.end, node);
  }
  const changes = new Map();
  for (const [range, details] of notes) {
    let node = typeof range === "number" ? nodes[range] : ranges.get(range);
    // Keep the exact syntax node for one-to-one transfers, even in Syntax view.
    if (!exact) {
      while (child.has(node)) node = child.get(node);
      if (node?.kind === "identifier" && nodes[node.parent]?.kind === "field_expression") node = nodes[node.parent];
    }
    if (!node?.detailKey) continue;
    if (node.annotation?.label === details.label && node.annotation?.description === details.description) continue;
    changes.set(node.detailKey, { previous: node.annotation, details });
  }
  return changes;
}

module.exports = { draftDetails, extractedDetails, mappedDetails, connectedDetails };
