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

// Node ids a probe can show: inside effect() and inside helper functions,
// except helpers only position() runs (the probe's own rule).
function effectMembers(nodes) {
  const effect = nodes.findIndex(n => n.function?.name === "effect");
  const position = nodes.findIndex(n => n.function?.name === "position");
  const inEffect = calledFrom(nodes, effect);
  const vertexOnly = [...calledFrom(nodes, position)].filter(f => !inEffect.has(f));
  const roots = nodes.flatMap((n, i) => n.function && !vertexOnly.includes(i) ? [i] : []);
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
