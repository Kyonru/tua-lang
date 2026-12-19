"use strict";

// Preview cards have known dimensions. Allocate stable endpoints in the
// order of the opposite cards so fan-out and fan-in wires remain distinct.
function spreadPreviewPorts(edges, positions, nodeHeight) {
  const offsets = edges.map(() => ({ source: 0, target: 0 }));
  for (const endpoint of ["source", "target"]) {
    const opposite = endpoint === "source" ? "target" : "source";
    const groups = new Map();
    edges.forEach((edge, index) => {
      const id = edge[endpoint];
      if (!positions.has(id) || !positions.has(edge[opposite])) return;
      const group = groups.get(id) || [];
      group.push(index);
      groups.set(id, group);
    });
    for (const group of groups.values()) {
      group.sort((a, b) =>
        positions.get(edges[a][opposite]).y - positions.get(edges[b][opposite]).y ||
        a - b);
      const spacing = Math.min(14, (nodeHeight - 16) / Math.max(1, group.length - 1));
      group.forEach((index, slot) => {
        offsets[index][endpoint] = (slot - (group.length - 1) / 2) * spacing;
      });
    }
  }
  return offsets;
}

module.exports = { spreadPreviewPorts };
