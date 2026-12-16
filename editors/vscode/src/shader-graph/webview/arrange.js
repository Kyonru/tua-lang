"use strict";

const { arrangeCalculations } = require("./calculation-layout");

// Work on copies. A failed arrangement must leave the entire selection alone.
function arrange(cards, edges, selected, mode) {
  const moving = cards.filter(c => selected.has(c.id)).map(c => ({
    ...c, handles: c.handles || [], position: { ...c.position },
    data: { ...c.data, origin: { ...c.position } },
  }));
  const fixed = cards.filter(c => !selected.has(c.id));
  const space = mode.startsWith("space-");
  if (moving.length < (space ? 3 : 2)) throw Error(space ? "Select at least three cards to space." : "Select at least two cards.");
  const min = axis => Math.min(...moving.map(c => c.position[axis]));
  if (mode === "arrange") {
    const left = min("x"), top = min("y");
    arrangeCalculations(moving, edges);
    const dx = left - min("x"), dy = top - min("y");
    for (const card of moving) {
      card.position.x += dx;
      card.position.y += dy;
    }
  } else {
    const axis = mode.endsWith("-x") ? "x" : "y";
    const size = axis === "x" ? "width" : "height";
    moving.sort((a, b) => a.position[axis] - b.position[axis]);
    const start = min(axis);
    const last = moving.at(-1);
    const available = last.position[axis] + last[size] - start - moving.reduce((n, card) => n + card[size], 0);
    const gap = Math.max(32, available / (moving.length - 1));
    let next = start;
    for (const c of moving) {
      c.position[axis] = Math.round(next);
      if (space) next += c[size] + gap;
    }
    // When aligning cards on top of each other, keep their reading order.
    if (!space) {
      const other = axis === "x" ? "y" : "x";
      moving.sort((a, b) => a.position[other] - b.position[other]);
      let end = -Infinity;
      for (const c of moving) {
        c.position[other] = Math.max(end, c.position[other]);
        end = c.position[other] + (other === "x" ? c.width : c.height) + 32;
      }
    }
  }
  // Shift the entire arrangement past obstacles, keeping spacing intact.
  // A second pass starts at this same clear corner.
  const tight = "Not enough room to arrange these cards. Move the selection or select fewer cards.";
  let shift = 0;
  const blocked = [];
  for (const a of moving) {
    for (const b of fixed) {
      if (a.position.x >= b.position.x + b.width + 16 || b.position.x >= a.position.x + a.width + 16) continue;
      if (blocked.length >= 100000) throw Error(tight);
      blocked.push([b.position.y - a.position.y - a.height - 16, b.position.y + b.height + 16 - a.position.y]);
    }
  }
  for (const [start, end] of blocked.sort((a, b) => a[0] - b[0])) {
    if (start < shift) shift = Math.max(shift, end);
  }
  const original = new Map(cards.map(c => [c.id, c]));
  return moving.map(c => {
    const { position, data } = original.get(c.id);
    c.position.y += shift;
    if (c.type !== "draft" && (!data.canPosition || Math.abs(c.position.x - data.origin.x) > 2000 ||
        Math.abs(c.position.y - data.origin.y) > 2000)) throw Error(tight);
    return { id: c.id, dx: Math.round(c.position.x - position.x), dy: Math.round(c.position.y - position.y) };
  });
}

module.exports = { arrange };
