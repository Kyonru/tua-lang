"use strict";

// Shared results turn the expression tree into a graph. Work backwards
// from the outputs so every producer sits left of all its consumers.
function arrangeCalculations(cards, edges) {
  const byId = new Map(cards.map(card => [card.id, {
    card, inputs: [], pending: 0, depth: 0, sum: 0, uses: 0,
  }]));
  for (const edge of edges) {
    const source = byId.get(edge.source);
    const target = byId.get(edge.target);
    if (!source || !target) continue;
    const port = target.card.handles.find(h => h.type === "target" && h.id === edge.targetHandle);
    target.inputs.push({ source, y: port?.y ?? target.card.height / 2 });
    source.pending++;
  }
  const queue = [...byId.values()].filter(item => !item.pending);
  const columns = [];
  for (const item of queue) {
    (columns[item.depth] ??= []).push(item);
    for (const { source } of item.inputs) {
      source.depth = Math.max(source.depth, item.depth + 1);
      if (--source.pending === 0) queue.push(source);
    }
  }
  // Keep the original placement for incomplete or cyclic snapshots.
  if (queue.length !== cards.length) return;

  for (const column of columns) {
    // Keep siblings in port order, and center shared cards among their uses.
    const center = item => item.sum / (item.uses || 1);
    column.sort((a, b) => center(a) - center(b));
    let y = -column.reduce((sum, item) => sum + item.card.height + 32, 0) / 2;
    for (const { card, depth, inputs } of column) {
      const origin = { x: -depth * (card.width + 72), y: Math.round(y) };
      card.position.x += origin.x - card.data.origin.x;
      card.position.y += origin.y - card.data.origin.y;
      card.data.origin = origin;
      for (const input of inputs) {
        input.source.sum += origin.y + input.y;
        input.source.uses++;
      }
      y += card.height + 32;
    }
  }
}

module.exports = { arrangeCalculations };
