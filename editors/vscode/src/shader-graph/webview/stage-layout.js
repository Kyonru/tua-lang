"use strict";

// Membership follows lexical ownership, never proximity to a rectangle.
// Keep authored offsets independent of folding and of the other stage's drags.
function bounds(cards, automatic = false) {
  let x = Infinity, y = Infinity, right = -Infinity, bottom = -Infinity;
  for (const card of cards) {
    const p = automatic ? card.data.origin : card.position;
    x = Math.min(x, p.x);
    y = Math.min(y, p.y);
    right = Math.max(right, p.x + card.width);
    bottom = Math.max(bottom, p.y + card.height);
  }
  return { x: x - 32, y: y - 86, width: Math.max(380, right - x + 64), height: bottom - y + 118 };
}

function stageRegions(model, { nodes, scope, syntax, foldedStages = new Set() }, reveal) {
  if (syntax) return;
  const owners = new Map();
  for (const node of nodes) {
    const socket = node.socket;
    if (socket?.stage === "vertex" || socket?.stage === "pixel") {
      const previous = owners.get(socket.stage);
      if (previous != null && previous !== socket.owner) return;
      owners.set(socket.stage, socket.owner);
    }
  }
  if (owners.size !== 2 || scope != null && ![...owners.values()].includes(scope)) return;
  const membership = [];
  const stages = new Map();
  for (const stage of ["vertex", "pixel"]) {
    const index = owners.get(stage);
    const fn = nodes[index];
    if (!fn?.function) return;
    if (reveal != null && reveal >= fn.start && reveal < fn.end) foldedStages.delete(stage);
    membership[index] = stage;
    stages.set(stage, { index, stage, title: stage === "vertex" ? "Vertex" : "Pixel",
      name: fn.function.name, focused: scope === index, folded: scope == null && foldedStages.has(stage), cards: [] });
  }
  nodes.forEach((node, i) => { membership[i] ??= membership[node.parent]; });
  const shared = [];
  for (const card of model.nodes) {
    const entry = card.data;
    const stage = membership[entry.sourceIndex];
    if (!stage) {
      shared.push(card);
      continue;
    }
    entry.stage = stage;
    stages.get(stage).cards.push(card);
    if (entry.boundary === stage) {
      entry.title = stage === "vertex" ? "Vertex Position" : "Pixel Color";
    } else if (entry.coordinate || entry.node.socket?.love ||
        entry.node.kind === "identifier" && entry.node.socket?.binding == null &&
        nodes[owners.get(stage)].function.inputs?.includes(entry.node.label)) {
      entry.family = stages.get(stage).title + " input";
      entry.category = "Input";
    }
  }

  // Interpolators share one labelled lane per varying between the stages.
  const lanes = new Map();
  for (const edge of model.edges) {
    if (edge.interpolated && !lanes.has(edge.label)) lanes.set(edge.label, lanes.size);
  }
  const hidden = new Set();
  model.stages = [];
  let next = 0;
  if (shared.length) {
    const box = bounds(shared, true);
    next = box.y + box.height + 40;
  }
  for (const { cards, ...region } of stages.values()) {
    if (!cards.length) continue;
    const box = bounds(cards, true);
    const dy = next - box.y;
    let diagnosticCount = 0;
    for (const card of cards) {
      card.position = { ...card.position, y: card.position.y + dy };
      card.data.origin = { ...card.data.origin, y: card.data.origin.y + dy };
      diagnosticCount += card.data.node?.diagnostics?.length || 0;
      if (region.folded) hidden.add(card.id);
    }
    next += box.height + 52 * Math.max(1, lanes.size);
    model.stages.push({ ...region, ...bounds(cards), count: cards.length, diagnosticCount });
  }
  if (model.stages.length === 2 && lanes.size) {
    const pixel = model.stages[1];
    for (const edge of model.edges) {
      if (edge.interpolated) edge.data = { ...edge.data, crossing: pixel.y - 26 - lanes.get(edge.label) * 52 };
    }
  }
  if (hidden.size) {
    model.nodes = model.nodes.filter(n => !hidden.has(n.id));
    model.edges = model.edges.filter(e => !hidden.has(e.source) && !hidden.has(e.target));
    model.nodes.forEach((n, i) => { n.data.index = i; });
  }
}

module.exports = { stageRegions, bounds };
