"use strict";

// The functions `start` runs, itself included, following calls by node index.
function calledFrom(nodes, start) {
  const found = new Set(start >= 0 ? [start] : []);
  const owner = i => {
    while (i != null && !nodes[i].function) i = nodes[i].parent;
    return i;
  };
  for (const f of found) {
    nodes.forEach((n, i) => {
      if (nodes[n.callee]?.function && owner(n.parent) === f) found.add(n.callee);
    });
  }
  return found;
}

// Node ids a probe can show: inside any function when the shader has effect().
// Several position() functions are ambiguous, so neither they nor the helpers
// only they run have previews (the probe's own rule).
function effectMembers(nodes) {
  const effect = nodes.findIndex(n => n.function?.name === "effect");
  const positions = nodes.flatMap((n, i) => n.function?.name === "position" ? [i] : []);
  const inEffect = calledFrom(nodes, effect);
  const hidden = new Set(positions.length > 1 ? positions.flatMap(i => [...calledFrom(nodes, i)]).filter(f => !inEffect.has(f)) : []);
  const roots = nodes.flatMap((n, i) => n.function && !hidden.has(i) ? [i] : []);
  const memo = new Map(roots.map(i => [i, true]));
  const inside = i => {
    if (i == null || i < 0) return false;
    if (memo.has(i)) return memo.get(i);
    memo.set(i, false);
    const result = inside(nodes[i].parent);
    memo.set(i, result);
    return result;
  };
  return new Set(effect < 0 ? [] : nodes.filter((_, i) => inside(i)).map(n => n.id));
}

module.exports = { calledFrom, effectMembers };
